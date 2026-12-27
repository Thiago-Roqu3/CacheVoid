<div align="center">
  <img src="images/CacheVoid.png" width="104" alt="Logo do CacheVoid">
  <h1>CacheVoid</h1>
  <p>Limpeza de caches, inicialização e ajustes do Windows em um aplicativo portátil.</p>
  <p>
    <a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/Thiago-Roqu3/CacheVoid?style=flat-square&color=63e1f3&label=vers%C3%A3o"></a>
    <a href="https://github.com/Thiago-Roqu3/CacheVoid/actions/workflows/windows.yml"><img alt="Testes no Windows" src="https://github.com/Thiago-Roqu3/CacheVoid/actions/workflows/windows.yml/badge.svg"></a>
    <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-6479f4?style=flat-square">
    <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-bb9aff?style=flat-square">
  </p>
  <p><strong><a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest/download/CacheVoid.exe">Baixar CacheVoid.exe</a></strong> · <a href="https://github.com/Thiago-Roqu3/CacheVoid/releases/latest">Versões e checksums</a> · <a href="SECURITY.md">Segurança</a> · <a href="CONTRIBUTING.md">Contribuir</a></p>
</div>

O CacheVoid analisa os discos locais, estima quanto espaço os caches ocupam e mostra os arquivos selecionados antes da exclusão. Feito em Rust para Windows x64, funciona sem instalação e permite limpar arquivos offline.

**Novidades da [versão 2.2.2](CHANGELOG.md)** · [Desempenho máximo](#dynamic-boost-performance), verificação do estacionamento de núcleos em tempo real e proteção de pastas de código-fonte. [Como atualizar](#como-atualizar) · [Primeira limpeza](#primeira-limpeza) · [Otimização do PC](#otimização-do-pc) · [Dados e atualizações](#dados-locais-e-atualizações)

![Tela inicial do CacheVoid com os maiores caches, o espaço livre e o histórico de uma unidade](docs/inicio.png)

<sub>Demonstração da versão 2.0.0 em português. O espaço recuperável varia conforme os arquivos em uso e o perfil escolhido.</sub>

## Como atualizar

Feche o aplicativo pela bandeja e substitua o executável. Mantenha `%LOCALAPPDATA%\CacheVoid` para preservar as exclusões, o histórico e os backups. A versão 2.2 reúne a limpeza no Início e nas unidades. As telas Guard, Aplicativos, Analisador, Developer e Gamer foram removidas. Se usava o Guard, revise a entrada de inicialização. O parâmetro `--tray` continua disponível.

**Atualizando da v1?** [Veja o que mudou na v2.0.0](CHANGELOG.md) e confira a orientação sobre preferências de GPU antes de substituir o executável. Para diminuir o movimento da interface, abra **Ajustes → Reduzir animações → Salvar ajustes**.

## Como começar

Baixe o executável ou extraia o pacote ZIP em uma pasta própria. Não há instalador. Use sua conta normal para a limpeza. Os recursos que dependem de administrador são identificados na interface.

Para conferir o download no PowerShell, abra a pasta do arquivo e execute `Get-FileHash .\CacheVoid.exe -Algorithm SHA256`. Compare o resultado com a linha de `CacheVoid.exe` no arquivo `SHA256.txt` da mesma versão. O executável desta versão não tem assinatura Authenticode.

| Quero… | Onde começar |
|---|---|
| Limpar caches de navegadores e IDEs | **Início** → **Revisar e limpar** |
| Proteger arquivos ou pastas | **Ajustes** → **Exclusões** |
| Consultar a saúde de um SSD | Selecione a letra da unidade na barra lateral |
| Gerenciar programas ao entrar no Windows | **Otimização do PC** → **Inicialização** |
| Ver CPU, memória e energia | **Otimização do PC** |
| Conferir o resultado de uma limpeza | **Ajustes** → **Mais opções** → **Histórico** |

> [!WARNING]
> A exclusão é permanente e não passa pela Lixeira. **Selecionar tudo** inclui itens de revisão manual. As seleções de outros filtros continuam marcadas. Confira os caminhos na tela de confirmação.

## Primeira limpeza

1. Abra **CacheVoid.exe**. A análise inicial percorre os discos locais. Feche os aplicativos que pretende limpar.
2. Entre em **Todos os discos**, escolha uma unidade ou use os atalhos da bandeja para temporários, navegadores e desenvolvimento.
3. Para uma seleção conservadora, use **Marcar reconhecidos**. **Selecionar tudo** inclui os itens visíveis de revisão manual e mantém marcações anteriores, mesmo quando ocultas pelo filtro.
4. Clique em **Revisar seleção**. Confira os caminhos, desmarque tudo que deseja manter e confirme a exclusão permanente. Só então pressione **Excluir permanentemente**.

A análise ignora pastas de código chamadas `src`. Uma pasta com cache no nome pode conter trabalho pessoal. O reconhecimento por nome, caminho e processo é uma estimativa. Mantenha backups. A validação pode rejeitar arquivos em uso ou alterados. Pastas parcialmente removidas podem gerar uma falha. A variação de espaço livre também depende de outras gravações no disco.

## Otimização do PC

Acesse **Otimização do PC** logo abaixo de Início no menu lateral. O painel atualiza o uso de CPU, RAM física e espaço ocupado nos discos a cada segundo enquanto está aberto. A primeira leitura de CPU precisa de duas amostras. O uso de disco indica capacidade ocupada, não velocidade de leitura ou escrita.

O **Gerenciador de inicialização** funciona dentro do CacheVoid. Os atalhos para o Gerenciador de Tarefas e o painel de energia continuam disponíveis.

- **Inicialização** reúne em uma lista as entradas Run, as pastas de inicialização e os aplicativos empacotados. Busque pelo nome ou caminho. As entradas compatíveis permitem ativar e desativar após confirmação. Itens sem permissão ou sem suporte aparecem para consulta.
- **Saúde do SSD** aparece apenas na tela da unidade selecionada. O Windows informa o estado e, quando disponíveis, temperatura e desgaste consumido. Não há estimativa de vida útil.

<details>
<summary>Visão geral de CPU e memória com dados de demonstração da versão 2.0.0</summary>

![Visão geral da otimização](docs/otimizacao.png)

</details>

### Ajustes

O grupo **Interface** permite abrir submenus sem atraso configurado (0 ms) e arrastar janelas pelo contorno. Os ajustes foram inspirados no [Winutil](https://github.com/ChrisTitusTech/winutil/blob/main/config/tweaks.json). Se você aplicou 200 ms pelo CacheVoid, restaure esse ajuste antes de aplicar 0 ms. O grupo **Jogos** permite ocultar o painel inicial da Game Bar. O grupo **Privacidade** permite desativar a personalização com dados de diagnóstico.

Em **Minha conta**, pesquise por nome, grupo ou valor do Registro. Os perfis **Desempenho máximo** e **Menos sugestões** preparam uma seleção para revisão. **Grupo** seleciona uma categoria. **Selecionar tudo** e **Restaurar tudo** respeitam a pesquisa. Marcações ocultas também aparecem na revisão. **Desmarcar** limpa a seleção.

Os três atalhos de acessibilidade, a visualização geral de pastas e a otimização de jogos em janela exigem seleção manual. O CacheVoid preserva os demais parâmetros de acessibilidade e as preferências de HDR e VRR. A alteração de jogos em janela exige Windows 11. Confira os valores antes de confirmar. Pode ser necessário um novo login.

Em **Computador**, cada alteração exige administrador e confirmação individual. Políticas existentes são protegidas. É possível limitar as transferências de atualizações entre PCs, os apps da Store em segundo plano e o compartilhamento de atividades ou da área de transferência. Restringir apps em segundo plano pode interromper notificações e sincronização. O botão **Restaurar** remove a política criada pelo CacheVoid se ela ainda corresponder ao valor gravado. A edição do Windows pode limitar os efeitos.

Para desfazer ajustes de conta, marque os itens com backup ou use Restaurar tudo na mesma aba. O backup é individual e o lote pode ter falhas parciais. Se o valor atual divergir do esperado, a aplicação bloqueia a restauração desse item. Os backups em %LOCALAPPDATA%\CacheVoid precisam ser preservados até a restauração.

#### Proteções do Windows

Em **Otimização do PC → Ajustes → Computador**, as opções de segurança exigem administrador, reconhecimento do risco e confirmação individual. Os perfis e a seleção em lote não incluem essas opções. Mantenha as proteções em computadores compartilhados e de trabalho. O impacto das mitigações varia conforme a geração do processador, a versão do Windows e a carga de trabalho. A [análise da Microsoft](https://www.microsoft.com/en-us/security/blog/2018/01/09/understanding-the-performance-impact-of-spectre-and-meltdown-mitigations-on-windows-systems/) descreve diferenças entre PCs e servidores com uso intenso de entrada e saída.

- **VBS** mostra o [estado informado pelo Windows](https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity). Quando está habilitado, o CacheVoid permite solicitar a desativação por política local. Isso pode afetar o isolamento de credenciais e a integridade da memória. O app respeita políticas existentes e bloqueios do firmware.
- **Mitigações de CPU** usa a configuração documentada pela Microsoft para [Spectre v2 e Meltdown](https://support.microsoft.com/help/4073119). A desativação reduz a proteção contra exposição de dados e pode afetar outras mitigações. O cartão indica a configuração gravada. O estado efetivo depende do Windows, do processador e do microcódigo.

Reinicie manualmente para aplicar ou restaurar. A opção **Restaurar** remove apenas as configurações criadas pelo CacheVoid que continuam com os valores esperados. Não substitui políticas externas. O aplicativo não executa o script de referência.

### Internet

As abas Conexão e DNS permanecem acessíveis durante a rolagem. Em DNS, os controles de adaptador, protocolo, filtro e teste ficam acima da lista de provedores.

Em **Otimização do PC → Internet → Conexão**, clique em **Analisar conexão**. A tela mostra o link local e os contadores de erros RX/TX dos adaptadores ativos. Esses números não medem o desempenho da operadora.

A revisão compara a janela automática TCP do perfil Internet com `Normal`, e RSS e Task Offload com `Enabled`. O ganho depende da rede, da placa e do driver. Após confirmação, o app salva os valores anteriores e aplica as diferenças com privilégios de administrador. As alterações podem afetar todos os adaptadores e interromper conexões. Para desfazer, analise novamente e selecione **Restaurar conexão**. Se houver falha parcial, repita a análise para acessar a restauração.

#### DNS

Em **Otimização do PC → Internet → DNS**, escolha a conexão e IPv4 ou IPv6. O catálogo foi extraído das seis listas do arquivo DnsJumper.ini fornecido para o projeto (DNS Jumper 2.3, 2023). Ele contém 75 perfis e 146 endereços distintos. Os nomes e os grupos refletem o arquivo original. Verifique se o provedor escolhido ainda opera os endereços e oferece a filtragem esperada.

- **Testar** mede um perfil. **Testar visíveis** mede os perfis que correspondem ao filtro. A prévia mede 5 amostras por IP e serve para comparar provedores. Marque **Completo** e teste o perfil escolhido para habilitar a aplicação após 5.000 tentativas por IP. Até seis endereços são medidos em paralelo, com intervalo mínimo de 200 ms por fila. Cancelar interrompe a rodada e impede aplicar resultados incompletos. As consultas são feitas para `example.com` via UDP 53, sem enviar o histórico de navegação. O envio usa o adaptador selecionado. VPNs e redes corporativas podem bloquear ou redirecionar consultas.
- Os resultados mostram a mediana das respostas válidas e o número de respostas por endereço. A lista prioriza a taxa de resposta e depois a mediana do primário. A medição não comprova a segurança do provedor.
- **Aplicar** exige a rodada completa com pelo menos 4.500 respostas válidas por endereço, revisão e confirmação. A troca requer permissões do Windows e pode interromper o acesso à rede. Para voltar, selecione o mesmo adaptador e protocolo e use **Restaurar**. O backup fica em `%LOCALAPPDATA%\CacheVoid`. O CacheVoid não sobrescreve um valor divergente alterado fora do aplicativo.

O painel usa as APIs de configuração de DNS do Windows 10 build 19041 ou posterior. O catálogo é embutido. O executável do DNS Jumper não é necessário.

### Dynamic Boost Performance

Abra **Otimização do PC → Energia** para ativar o **Dynamic Boost Performance - Max**. Na primeira abertura desta versão, o CacheVoid também oferece a ativação se o perfil precisar ser instalado ou atualizado. O plano só muda após confirmação.

1. **Instalar e ativar** cria uma cópia do plano atual, preservando as configurações de tela, disco e botões. O app confere os parâmetros antes de reutilizar um plano existente. Se houver mais de um plano compatível e a escolha for ambígua, ele interrompe a operação.
2. **Desempenho máximo** define os estados mínimo e máximo da CPU em 100% e solicita que todos os núcleos permaneçam disponíveis na tomada e na bateria. Em dispositivos compatíveis, também solicita boost agressivo, prioridade de desempenho e remove o teto de frequência do plano. A frequência real varia com o hardware, a temperatura e a carga.
3. **Verifique os contadores** de processadores lógicos disponíveis e estacionados. A tela consulta o Windows a cada segundo. Um processador disponível pode estar ocioso. O [CPMinCores em 100%](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-core-parking-cpmincores) desativa o estacionamento pelo algoritmo de energia. Se o limite global estiver em zero, o app mostra a correção antes de aplicá-la. Pode ser necessário abrir como administrador.
4. **Restaurar anterior** reativa o plano salvo e mantém a cópia instalada. Se o app corrigiu o limite global, também restaura o valor anterior. Preserve a pasta de backups.

O uso de energia, a temperatura e o ruído podem aumentar. Em notebooks, a bateria pode durar menos. As proteções térmicas e os ajustes de segurança do Windows permanecem independentes do plano.

### Manutenção

Antes de limpar versões substituídas, analise o espaço dos componentes. A limpeza usa DISM sem `/ResetBase` e não pode ser desfeita pelo CacheVoid. O app pede confirmação separada para limpar o cache DNS e para cada reparo. DISM pode baixar componentes. SFC e DISM exigem administrador, podem demorar e não têm restauração pelo aplicativo. Aguarde até o final.

Veja a [comparação com o painel de referência](COBERTURA.md) para conhecer os limites de cada área.

## Menu lateral

Em **Acesso rápido** fica apenas **Ajustes**. Dentro de Ajustes, abra **Mais opções** para consultar o Histórico.

- **Ajustes** oferece os perfis Rápida, Padrão, Profunda e Personalizada. Desenvolvimento pode exigir novos downloads. Salve os ajustes antes de sair.
- **Histórico** registra até 100 limpezas, com grupos, falhas e espaço livre por unidade.

Ao iniciar com `--tray`, o CacheVoid usa o menu nativo do Windows e só carrega a interface gráfica e inicia a varredura da tela inicial ao abrir a janela. Após a primeira abertura, minimizar mantém a interface carregada para preservar o estado da sessão. Os atalhos da bandeja podem iniciar diretamente a análise escolhida. Minimizar durante uma varredura permite que ela termine.

Minimize para a bandeja. Clique com o botão esquerdo para o menu compacto e com o direito para todos os atalhos. **Sair do CacheVoid** encerra o monitor.

## Dados locais e atualizações

Preferências e histórico ficam em `%LOCALAPPDATA%\CacheVoid` e podem incluir caminhos locais. Não há telemetria. A análise funciona offline. Os testes opcionais de DNS, as atualizações e alguns reparos do Windows podem acessar a rede.

### Escolher como atualizar

Em **Ajustes → Idioma e atualizações**, escolha uma opção e clique em **Salvar ajustes**.

- **Manual**. Deixe os dois controles desligados. Use **Verificar atualização** quando quiser.
- **Verificar ao abrir**. Se existir uma versão estável mais nova, o app baixa o executável em `%LOCALAPPDATA%\CacheVoid` para instalação manual.
- **Instalar novas versões automaticamente**. Também ativa a verificação ao iniciar. O CacheVoid confere o formato do executável e o SHA-256 informado pelo GitHub, guarda a versão anterior em um arquivo `.bak` na mesma pasta e troca o executável sem fechar a sessão atual. Saia pela bandeja e reabra o programa para usar a atualização. Em caso de falha da troca, consulte a mensagem em Ajustes para localizar o download manual.

A instalação automática vem desligada, inclusive para quem já verificava atualizações. Ela exige execução sem elevação, requer permissão de escrita na pasta e só funciona em compilações com `CACHEVOID_RELEASE_REPO=Thiago-Roqu3/CacheVoid`. O app valida nome, URL, tamanho, formato PE x64 e hash. O hash vem da mesma publicação. Veja [como verificar o binário e recuperar a versão anterior](SECURITY.md).

## Compilação no Windows

Instale Rust estável MSVC x64, Visual Studio Build Tools com C++ e o Windows SDK. O Cargo usa a pasta target por padrão. Para poupar espaço na unidade do sistema, defina CARGO_TARGET_DIR em outra unidade.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Para incluir as verificações locais de discos e rede, execute `cargo test --release --locked -- --include-ignored`. Os testes de exclusão usam arquivos temporários próprios. O fluxo do GitHub Actions gera um artefato para revisão sem publicar releases. Veja as [instruções para contribuir e auditar as dependências](CONTRIBUTING.md).
