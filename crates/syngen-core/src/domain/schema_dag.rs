//! Schema dependency DAG — topological ordering for multi-schema generation.
//!
//! Builds a directed acyclic graph from schema dependencies and Reference fields,
//! then produces a topological ordering so parent schemas are generated before
//! children that reference them.

use crate::config::{FieldTypeConfig, SchemaConfig};
use crate::{CoreError, Result};
use std::collections::{HashMap, HashSet, VecDeque};

/// A directed acyclic graph of schema dependencies.
///
/// Edges point from parent → child (i.e., child depends on parent).
/// The topological order guarantees parents are generated first.
#[derive(Debug)]
pub struct SchemaDAG {
    /// Schema names in topological order (parents first)
    order: Vec<String>,
    /// child → set of parent schema names
    dependencies: HashMap<String, HashSet<String>>,
}

impl SchemaDAG {
    /// Build the DAG from a list of schema configs.
    ///
    /// Extracts edges from:
    /// 1. `SchemaConfig.dependencies` (explicit declarations)
    /// 2. `FieldTypeConfig::Reference { reference }` fields (implicit FK edges)
    ///
    /// Returns `Err` if a cycle is detected.
    pub fn from_schemas(schemas: &[SchemaConfig]) -> Result<Self> {
        let schema_names: HashSet<&str> = schemas.iter().map(|s| s.name.as_str()).collect();

        // Build adjacency: child → {parents}
        let mut dependencies: HashMap<String, HashSet<String>> = HashMap::new();
        for schema in schemas {
            dependencies.entry(schema.name.clone()).or_default();
        }

        for schema in schemas {
            // Explicit dependencies
            if let Some(deps) = &schema.dependencies {
                for dep in deps {
                    if schema_names.contains(dep.schema.as_str()) {
                        dependencies
                            .entry(schema.name.clone())
                            .or_default()
                            .insert(dep.schema.clone());
                    }
                }
            }

            // Implicit dependencies from Reference fields
            for field in &schema.fields {
                if let FieldTypeConfig::Reference { reference } = &field.field_type {
                    if schema_names.contains(reference.schema.as_str())
                        && reference.schema != schema.name
                    {
                        dependencies
                            .entry(schema.name.clone())
                            .or_default()
                            .insert(reference.schema.clone());
                    }
                }
            }
        }

        // Kahn's algorithm for topological sort
        let mut in_degree: HashMap<&str, usize> = HashMap::new();
        for name in &schema_names {
            in_degree.insert(name, 0);
        }
        for (child, parents) in &dependencies {
            // in_degree counts how many parents a node has
            *in_degree.entry(child.as_str()).or_insert(0) = parents.len();
        }

        let mut queue: VecDeque<&str> = VecDeque::new();
        for (&name, &deg) in &in_degree {
            if deg == 0 {
                queue.push_back(name);
            }
        }

        let mut order: Vec<String> = Vec::with_capacity(schemas.len());

        while let Some(node) = queue.pop_front() {
            order.push(node.to_string());

            // Find all children that depend on this node
            for (child, parents) in &dependencies {
                if parents.contains(node) {
                    let deg = in_degree.get_mut(child.as_str()).unwrap();
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(
                            schema_names.iter().find(|&&n| n == child.as_str()).unwrap(),
                        );
                    }
                }
            }
        }

        if order.len() != schemas.len() {
            // Find the schemas involved in the cycle
            let ordered_set: HashSet<&str> = order.iter().map(|s| s.as_str()).collect();
            let cycle_members: Vec<&str> = schema_names
                .iter()
                .filter(|&&n| !ordered_set.contains(n))
                .copied()
                .collect();

            return Err(CoreError::Schema {
                message: format!(
                    "Circular dependency detected among schemas: [{}]",
                    cycle_members.join(", ")
                ),
            });
        }

        Ok(Self {
            order,
            dependencies,
        })
    }

    /// Schema names in generation order (parents first).
    pub fn sorted_names(&self) -> &[String] {
        &self.order
    }

    /// Get the parent schemas that a given schema depends on.
    pub fn parents_of(&self, schema: &str) -> Vec<&str> {
        self.dependencies
            .get(schema)
            .map(|parents| parents.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default()
    }

    /// Returns true if schemas have no cross-schema dependencies.
    pub fn is_independent(&self) -> bool {
        self.dependencies.values().all(|parents| parents.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::*;

    fn simple_field(name: &str) -> FieldConfig {
        FieldConfig {
            name: name.to_string(),
            field_type: FieldTypeConfig::Uuid { version: None },
            required: Some(true),
            constraints: None,
            default: None,
            description: None,
        }
    }

    fn reference_field(name: &str, ref_schema: &str, ref_field: &str) -> FieldConfig {
        FieldConfig {
            name: name.to_string(),
            field_type: FieldTypeConfig::Reference {
                reference: ReferenceConfig {
                    schema: ref_schema.to_string(),
                    field: ref_field.to_string(),
                },
            },
            required: Some(true),
            constraints: None,
            default: None,
            description: None,
        }
    }

    fn schema(
        name: &str,
        fields: Vec<FieldConfig>,
        deps: Option<Vec<SchemaDependency>>,
    ) -> SchemaConfig {
        SchemaConfig {
            name: name.to_string(),
            version: None,
            fields,
            dependencies: deps,
            constraints: None,
            correlations: None,
            temporal: None,
            quality_profile: None,
        }
    }

    #[test]
    fn test_independent_schemas() {
        let schemas = vec![
            schema("users", vec![simple_field("id")], None),
            schema("products", vec![simple_field("id")], None),
        ];

        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        assert_eq!(dag.sorted_names().len(), 2);
        assert!(dag.is_independent());
    }

    #[test]
    fn test_linear_dependency() {
        let schemas = vec![
            schema("users", vec![simple_field("user_id")], None),
            schema(
                "orders",
                vec![
                    simple_field("order_id"),
                    reference_field("user_id", "users", "user_id"),
                ],
                None,
            ),
        ];

        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        let names = dag.sorted_names();
        assert_eq!(names[0], "users");
        assert_eq!(names[1], "orders");
        assert!(!dag.is_independent());
    }

    #[test]
    fn test_diamond_dependency() {
        // users ──┬──> orders
        //         └──> reviews
        // products ──> orders
        let schemas = vec![
            schema("users", vec![simple_field("user_id")], None),
            schema("products", vec![simple_field("product_id")], None),
            schema(
                "orders",
                vec![
                    simple_field("order_id"),
                    reference_field("user_id", "users", "user_id"),
                    reference_field("product_id", "products", "product_id"),
                ],
                None,
            ),
            schema(
                "reviews",
                vec![
                    simple_field("review_id"),
                    reference_field("user_id", "users", "user_id"),
                ],
                None,
            ),
        ];

        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        let names = dag.sorted_names();

        // users and products must come before orders and reviews
        let users_pos = names.iter().position(|n| n == "users").unwrap();
        let products_pos = names.iter().position(|n| n == "products").unwrap();
        let orders_pos = names.iter().position(|n| n == "orders").unwrap();
        let reviews_pos = names.iter().position(|n| n == "reviews").unwrap();

        assert!(users_pos < orders_pos);
        assert!(products_pos < orders_pos);
        assert!(users_pos < reviews_pos);
    }

    #[test]
    fn test_circular_dependency_detected() {
        let schemas = vec![
            schema(
                "a",
                vec![simple_field("id"), reference_field("b_id", "b", "id")],
                None,
            ),
            schema(
                "b",
                vec![simple_field("id"), reference_field("a_id", "a", "id")],
                None,
            ),
        ];

        let result = SchemaDAG::from_schemas(&schemas);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Circular dependency"));
    }

    #[test]
    fn test_explicit_dependencies() {
        let schemas = vec![
            schema("users", vec![simple_field("user_id")], None),
            schema(
                "orders",
                vec![simple_field("order_id")],
                Some(vec![SchemaDependency {
                    schema: "users".to_string(),
                    relationship: "foreign_key".to_string(),
                    field: Some("user_id".to_string()),
                }]),
            ),
        ];

        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        let names = dag.sorted_names();
        assert_eq!(names[0], "users");
        assert_eq!(names[1], "orders");
    }

    #[test]
    fn test_self_reference_ignored() {
        let schemas = vec![schema(
            "categories",
            vec![
                simple_field("id"),
                reference_field("parent_id", "categories", "id"),
            ],
            None,
        )];

        // Self-references should not create a cycle
        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        assert_eq!(dag.sorted_names().len(), 1);
    }

    #[test]
    fn test_parents_of() {
        let schemas = vec![
            schema("users", vec![simple_field("user_id")], None),
            schema("products", vec![simple_field("product_id")], None),
            schema(
                "orders",
                vec![
                    simple_field("order_id"),
                    reference_field("user_id", "users", "user_id"),
                    reference_field("product_id", "products", "product_id"),
                ],
                None,
            ),
        ];

        let dag = SchemaDAG::from_schemas(&schemas).unwrap();
        let parents = dag.parents_of("orders");
        assert_eq!(parents.len(), 2);
        assert!(parents.contains(&"users"));
        assert!(parents.contains(&"products"));
        assert!(dag.parents_of("users").is_empty());
    }
}
