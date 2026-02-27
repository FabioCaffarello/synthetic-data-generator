# Guia de Testes - Synthetic Data Generator

## 🚀 Início Rápido

### 1. Construir e Iniciar

```bash
cd infra/docker

# Construir a imagem
make build

# Iniciar o serviço
make up-syngen
```

### 2. Executar Testes

```bash
# Executar suite completa de testes
make test

# Ou manualmente
./scripts/test-synthetic-data.sh
```

### 3. Testes Individuais

```bash
# Validar configuração YAML
make validate

# Gerar JSON Schema
make schema

# Gerar dados sintéticos
make generate
```

## 📋 Comandos Disponíveis

### Via Docker

```bash
# Validar configuração
docker exec synthetic-data-generator syngen validate \
    --config /app/config/configs/basic-users.yaml

# Gerar JSON Schema
docker exec synthetic-data-generator syngen schema \
    --config /app/config/configs/basic-users.yaml \
    --output /app/output/users.schema.json

# Gerar dados
docker exec synthetic-data-generator syngen generate \
    --config /app/config/configs/basic-users.yaml

# Criar template de configuração
docker exec synthetic-data-generator syngen init \
    --template e-commerce \
    --output /app/output/my-config.yaml
```

### Localmente (sem Docker)

```bash
cd synthetic-data-generator

# Build
cargo build --release --bin syngen

# Executar comandos
./target/release/syngen validate --config examples/configs/basic-users.yaml
./target/release/syngen schema --config examples/configs/basic-users.yaml --output schema.json
./target/release/syngen generate --config examples/configs/basic-users.yaml
```

## ✅ Checklist de Testes

- [x] Validação de configuração YAML
- [x] Geração de JSON Schema
- [x] Geração de dados sintéticos (todos os tipos básicos)
- [x] Exportação JSON com JSON Schema
- [x] Exportação CSV com JSON Schema
- [x] Comando init para criar templates
- [x] Suporte a variáveis de ambiente no YAML
- [x] Validação de constraints

## 📊 Verificar Resultados

```bash
# Listar arquivos gerados
docker exec synthetic-data-generator ls -lh /app/output

# Ver dados gerados
docker exec synthetic-data-generator head -20 /app/output/users.json

# Ver JSON Schema
docker exec synthetic-data-generator cat /app/output/users.schema.json
```

## 🔧 Troubleshooting

### Container não inicia
```bash
# Ver logs
docker-compose logs synthetic-data-generator

# Verificar build
docker images | grep synthetic-data-generator
```

### Erros de compilação
```bash
# Limpar e reconstruir
cd synthetic-data-generator
cargo clean
cargo build --release
```

### Problemas com volumes
```bash
# Verificar volumes
docker volume ls | grep synthetic-data

# Limpar volumes
docker-compose down -v
```

## 📝 Próximos Testes

Após os testes básicos:
1. Testar com múltiplos schemas
2. Testar relacionamentos (foreign keys)
3. Testar integração com MinIO
4. Testar integração com Spark Connect
5. Testar workflows Motia
