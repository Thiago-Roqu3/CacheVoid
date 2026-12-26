<div align="center">
  <img src="images/CacheVoid.png" width="104" alt="Logo do CacheVoid">
  <h1>CacheVoid</h1>
  <p>Descubra o que ocupa espaço no Windows e escolha o que remover.</p>
  <p>
    <a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/Thiago-Roqu3/CacheVoid?style=flat-square&color=63e1f3&label=vers%C3%A3o"></a>
    <a href="https://github.com/Thiago-Roqu3/CacheVoid/actions/workflows/windows.yml"><img alt="Testes no Windows" src="https://github.com/Thiago-Roqu3/CacheVoid/actions/workflows/windows.yml/badge.svg"></a>
    <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-6479f4?style=flat-square">
    <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-bb9aff?style=flat-square">
  </p>
  <p><strong><a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest/download/CacheVoid.exe">Baixar CacheVoid.exe</a></strong> · <a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest">Versões e checksums</a> · <a href="SECURITY.md">Segurança</a> · <a href="CONTRIBUTING.md">Contribuir</a></p>
</div>

O CacheVoid é um aplicativo portátil para Windows x64 feito em Rust. Analise os discos locais, veja quanto cada aplicativo ocupa e confira os caminhos selecionados antes de excluir. A limpeza funciona offline e dispensa cadastro.

![Tela inicial do CacheVoid com os maiores caches, o espaço livre e o histórico de uma unidade](docs/inicio.png)

<sub>Interface em português com dados de demonstração. O espaço recuperável varia conforme os arquivos em uso e o perfil escolhido.</sub>

## Como começar

Baixe o executável ou extraia o pacote ZIP em uma pasta própria. Não há instalador. Use sua conta normal para a limpeza. Os recursos que dependem de administrador são identificados na interface.

Para conferir o download no PowerShell, abra a pasta do arquivo e execute `Get-FileHash .\CacheVoid.exe -Algorithm SHA256`. Compare o resultado com a linha de `CacheVoid.exe` no arquivo `SHA256.txt` da mesma versão. O executável desta versão não tem assinatura Authenticode.

| Quero… | Onde começar |
|---|---|
| Limpar caches de navegadores e IDEs | **Início** → **Revisar e limpar** |
| Proteger um projeto ou aplicativo | **Ajustes** → **Exclusões** ou **Aplicativos** → **Proteger** |
| Localizar arquivos grandes ou duplicados | **Analisador** → **Analisar** |
| Ver CPU, memória e energia | **Otimização do PC** |
| Receber um aviso quando faltar espaço | **Guard** |
| Conferir o resultado de uma limpeza | **Histórico** |

> [!WARNING]
> A exclusão é permanente e não passa pela Lixeira. **Selecionar tudo** inclui itens de revisão manual. As seleções de outros filtros continuam marcadas. Confira os caminhos na tela de confirmação.

## Primeira limpeza

1. Abra **CacheVoid.exe**. A análise inicial percorre os discos locais. Feche os aplicativos que pretende limpar.
2. Entre em **Todos os discos**, escolha uma unidade ou use os atalhos para temporários, navegadores e desenvolvimento.
3. Para uma seleção conservadora, use **Marcar reconhecidos**. **Selecionar tudo** inclui os itens visíveis de revisão manual e mantém marcações anteriores, mesmo quando ocultas pelo filtro.
4. Clique em **Revisar seleção**. Confira os caminhos, desmarque tudo que deseja manter e confirme a exclusão permanente. Só então pressione **Excluir permanentemente**.

Uma pasta com cache no nome pode conter trabalho pessoal. O reconhecimento por nome, caminho e processo é uma estimativa. Mantenha backups. A validação pode rejeitar arquivos em uso ou alterados. Pastas parcialmente removidas podem gerar uma falha. A variação de espaço livre também depende de outras gravações no disco.

## Otimização do PC

Acesse **Otimização do PC** logo abaixo de Início no menu lateral. O painel atualiza o uso de CPU, RAM física e espaço ocupado nos discos a cada segundo enquanto está aberto. A primeira leitura de CPU precisa de duas amostras. O uso de disco indica capacidade ocupada, não velocidade de leitura ou escrita.

Os botões abrem o Gerenciador de Tarefas, as configurações de aplicativos de inicialização e o painel de energia do Windows. Você decide o que ajustar. O CacheVoid não encerra processos nem muda o plano de energia automaticamente.

### Ajustes reversíveis

Escolha Interface, Jogos, Privacidade ou preferências individuais. Selecionar tudo marca alterações disponíveis. Revise os valores antes de confirmar. O símbolo ∅ indica ausência de valor. O CacheVoid lê novamente o Registro para verificar o resultado. A edição, a versão e as políticas do Windows podem limitar os efeitos. Pode ser necessário sair e entrar na conta.

Para desfazer, marque os itens com backup ou use Restaurar tudo na mesma aba. O backup é individual e o lote pode ter falhas parciais. Se o valor atual divergir do esperado, a aplicação bloqueia a restauração desse item. Os backups em %LOCALAPPDATA%\CacheVoid precisam ser preservados até a restauração.

### Jogos, energia e diagnóstico

- **GPU** aceita o caminho absoluto de um executável local. Revise a preferência de alto desempenho e confirme. Para desfazer, informe novamente o mesmo caminho. O CacheVoid não executa o jogo.
- **Energia** lista os planos instalados. Confirme a troca e restaure o plano anterior antes de testar outro.
- **Benchmark FPS** lê dois CSVs locais do PresentMon de até 32 MiB cada. Use um processo e uma cadeia de apresentação por arquivo, delimitador vírgula, ponto decimal e pelo menos 1000 intervalos válidos em milissegundos. A média usa 1000 dividido pelo intervalo médio. Os indicadores de 1% e 0,1% usam a média dos intervalos mais longos de cada fração.
- **Diagnósticos** reúne consultas do Windows. O teste de ping contata o endereço escolhido. O teste DNS consulta example.com três vezes por servidor público indicado no botão e calcula a mediana das respostas válidas. Nenhum desses testes troca o DNS. Os relatórios podem conter nomes de computador e dados de rede.
- **Windows** abre painéis nativos. Mudanças externas não são salvas pelo CacheVoid.
- **Manutenção** exige confirmação separada para limpar o cache DNS e para cada reparo. DISM pode baixar componentes. SFC e DISM exigem administrador, podem demorar e não têm restauração pelo aplicativo. Aguarde até o final.

Veja a [comparação com o painel de referência](COBERTURA.md) para conhecer os limites de cada área.

## Menu lateral

Role o menu para acessar as demais seções.

- **Aplicativos** agrupa os resultados por caminho. Use Proteger ou cadastre exclusões de arquivos e pastas em Ajustes. Há ícones nativos para aplicativos conhecidos e uma alternativa para os demais.
- **Ajustes** oferece os perfis Rápida, Equilibrada, Profunda e Personalizada. Desenvolvimento pode exigir novos downloads. Salve os ajustes antes de sair.
- **Analisador** exibe mapa proporcional por pasta, arquivos grandes e antigos, pastas vazias e crescimento entre medições. Comparar conteúdo lê os arquivos acima do limite e agrupa cópias por tamanho e SHA-256. A comparação pode demorar.
- **Developer** mostra projetos, artefatos de compilação, ambientes Python, SDKs Android, emuladores e dependências npm repetidas. Revise cada pasta de compilação separadamente. Para Docker Desktop, a confirmação própria autoriza o Docker local a remover cache de compilação sem uso há mais de sete dias. As exclusões de caminhos do CacheVoid não controlam o Docker.
- **Gamer** agrupa caches de drivers e launchers e localiza jogos e capturas. A indicação de resíduos usa idade e caminho. Confirme a instalação por conta própria. Jogos, capturas, ambientes, SDKs, duplicados e arquivos pessoais listados pelo analisador são para consulta.
- **Histórico** registra até 100 limpezas, com grupos, falhas e espaço livre por unidade.
- **Guard** verifica condições enquanto o programa estiver aberto. Oferece alertas de espaço e crescimento, análise diária, semanal ou a cada 30 dias, detecção do encerramento de um processo, pausa em tela cheia e modo silencioso. O monitor nunca confirma uma exclusão. Sem gatilhos configurados, o Guard não mantém uma tarefa de monitoramento ativa. A inicialização opcional usa a chave Run do usuário atual. Desative-a antes de mover o executável.

Ao iniciar com `--tray`, o CacheVoid usa o menu nativo do Windows e só carrega a interface gráfica e inicia a varredura da tela inicial ao abrir a janela. Após a primeira abertura, minimizar mantém a interface carregada para preservar o estado da sessão. Os atalhos da bandeja podem iniciar diretamente a análise escolhida. O Guard segue as condições configuradas enquanto o app está oculto. Minimizar durante uma varredura permite que ela termine.

Minimize para a bandeja. Clique com o botão esquerdo para o menu compacto e com o direito para todos os atalhos. **Sair do CacheVoid** encerra o monitor.

## Dados locais e atualizações

Preferências, histórico e até cinco medições do analisador ficam em `%LOCALAPPDATA%\CacheVoid` e podem incluir caminhos locais. Não há telemetria. A análise funciona offline. A verificação opcional de atualizações exige uma compilação com `CACHEVOID_RELEASE_REPO` no formato proprietário/repositório. O cliente consulta a última release do GitHub com tag vX.Y.Z, baixa CacheVoid.exe e compara o SHA-256 com o valor informado pela API. A substituição é manual. O executável da release aponta para este repositório. Os testes opcionais de ping e DNS, as atualizações e alguns reparos do Windows podem acessar a rede.

## Compilação no Windows

Instale Rust estável MSVC x64, Visual Studio Build Tools com C++ e o Windows SDK. O Cargo usa a pasta target por padrão. Para poupar espaço na unidade do sistema, defina CARGO_TARGET_DIR em outra unidade.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

Para incluir as três verificações de leitura dos discos locais, execute `cargo test --release --locked -- --include-ignored`. Os testes de exclusão usam arquivos temporários próprios. O fluxo do GitHub Actions gera um artefato para revisão sem publicar releases. Consulte o [histórico de versões](CHANGELOG.md) para conhecer os limites da versão atual.