# Contribuições

Para propor uma mudança, descreva o caso de uso em uma issue. Para falhas de segurança, siga a [política de segurança](SECURITY.md).

## Ambiente

Use Windows x64 com Rust estável MSVC, ferramentas de compilação do Visual Studio para C++ e Windows SDK. Compile a partir da raiz do repositório. Para armazenar artefatos em outra unidade, defina `CARGO_TARGET_DIR` antes de compilar. Mantenha `Cargo.lock` versionado. Uma compilação local sem `TRTWEAKS_RELEASE_REPO` não consulta atualizações.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

O GitHub Actions executa as duas modalidades de teste. Em depuração, o egui verifica também o tratamento das texturas nos testes sem janela. Para auditar as dependências, instale a mesma versão do cargo-audit usada na integração contínua.

```powershell
cargo install cargo-audit --version 0.23.0 --locked
cargo audit --deny warnings
```

## Testes opcionais no Windows

- `cargo test --release --locked -- --include-ignored` acrescenta leituras dos discos, caches, perfil, armazenamento, inicialização e rede local. A varredura pode demorar. Não compartilhe saídas que contenham dados pessoais.
- Para o teste real dos dois ajustes de CPU, feche outros gerenciadores de energia e execute `.\scripts\test-cpu-plan.ps1 -Release`. O script compila antes de mudar o plano, ativa uma cópia temporária, prepara nela mínimo de 5%, máximo de 90% e boost desligado na tomada, testa aplicação e restauração pelo app e compara os valores com o powercfg. Ao terminar reativa o original, remove a cópia e confere a lista e as configurações. Não interrompa o PowerShell durante o teste. Se o sistema for desligado, use os identificadores impressos no começo para reativar o plano original antes de excluir a cópia.
- O teste de energia inativo só cria e remove uma cópia temporária e inativa se a variável `TRTWEAKS_TEST_POWER_PLAN` estiver definida. Execute o bloco em uma sessão de teste separada. Confira a lista de planos ao final se houver interrupção.

```powershell
$env:TRTWEAKS_TEST_POWER_PLAN = '1'
try {
    cargo test --release --locked temporary_profile_roundtrip -- --ignored --test-threads=1
} finally {
    Remove-Item Env:TRTWEAKS_TEST_POWER_PLAN
}
```

Os testes de DNS usam servidores locais. Os testes de limpeza usam pastas descartáveis. Para validar alterações administrativas reais, use uma máquina virtual descartável com snapshot. Não execute reparos nem desative proteções no computador de uso diário para testar um pull request.

## Antes de abrir um pull request

- Adicione testes para o comportamento novo e as situações de erro. Use arquivos temporários nos testes de remoção.
- Preserve a confirmação explícita e as exclusões do usuário. Para um novo ajuste, verifique a restauração do valor anterior e o caso de valor inicialmente ausente.
- Inclua textos em português, inglês e espanhol e descreva a validação no Windows.
- Revise as capturas de tela e os arquivos anexados para remover dados pessoais.
