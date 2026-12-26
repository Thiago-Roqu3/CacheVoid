# Contribuições

Para propor uma mudança, descreva o caso de uso em uma issue. Para falhas de segurança, siga a [política de segurança](SECURITY.md).

## Ambiente

Use Windows x64 com Rust estável MSVC, ferramentas de compilação do Visual Studio para C++ e Windows SDK. Compile a partir da raiz do repositório.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Os três testes opcionais de leitura dos discos podem demorar. Para incluí-los, use `cargo test --release --locked -- --include-ignored`. Execute a auditoria com `cargo audit` se tiver o cargo-audit instalado.

## Antes de abrir um pull request

- Adicione testes para o comportamento novo e as situações de erro. Use arquivos temporários nos testes de remoção.
- Preserve a confirmação explícita e as exclusões do usuário. Para um novo ajuste, verifique a restauração do valor anterior e o caso de valor inicialmente ausente.
- Inclua textos em português, inglês e espanhol e descreva a validação no Windows.
- Revise as capturas de tela e os arquivos anexados para remover dados pessoais.
