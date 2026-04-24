## Summary

Brief description of the changes and motivation.

## Changes

- 

## Crate(s) Modified

- [ ] syngen-core
- [ ] syngen-infrastructure
- [ ] syngen-application
- [ ] syngen-cli
- [ ] syngen-streaming
- [ ] syngen-kafka

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature that would break existing configs or API)
- [ ] Refactoring (no functional changes)
- [ ] Documentation
- [ ] CI/CD or tooling

## Testing

- [ ] Existing tests pass (`cargo test --workspace`)
- [ ] New tests added for the changes
- [ ] Manually tested with example configs

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] Public types have `///` doc comments
- [ ] No `unwrap()` in production code without `// SAFETY:` comment
- [ ] Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
