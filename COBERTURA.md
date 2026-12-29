# Cobertura do TR Tweaks 2.7.3

**GPU e Quadros** reúne preferência de alto desempenho por executável, atalhos de seleção nas três marcas, leitura de Resizable BAR via IGCL nas dedicadas compatíveis, requisitos de shaders e memória por processo 3D. O comparador identifica quadros gerados nos formatos reconhecidos e aceita dados opcionais de exibição e clique. Veja [limites e restauração](docs/gpu-jogos.md).

**Perfis CPU + iGPU** agrupa quatro modos de energia e gráficos, com detecção de processadores Intel e AMD, políticas de CPU por fonte, leitura dos módulos de RAM e amostra de uso 3D por PID. Os perfis 3D utilizam os mesmos controles, confirmações e backups dos painéis Intel IGCL e AMD ADLX. O comparador aceita tempos opcionais de trabalho e espera do PresentMon.

A aba **Avançado** integra treze ajustes de conta, energia e computador, com leitura de CPU, memória e diagnósticos do Windows. Modo de Jogo e captura reutilizam as preferências de conta. Não conte essas opções em duplicidade.

Este documento compara as funções disponíveis com versões específicas do Raul Otimização e do WinUtil. Consulte o [guia de uso](README.md) e a [política de segurança](SECURITY.md) antes de aplicar alterações.

Análise estática da [revisão ae6ddb7](https://github.com/Raultrinask/painelraulteste/tree/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa). A revisão incluiu o [menu](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/menu.mjs), o [catálogo](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/tweaksCatalog.js), scripts e módulos de integração. O instalador e os binários externos não foram executados nem distribuídos. O código do TR Tweaks é uma implementação própria em Rust. A análise cobre as funções identificadas no código público, sem validar o instalador ou recursos remotos.

Também foram comparados o [script de ajustes do Raul](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/resources/scripts/optimize.ps1) e as [69 entradas de configuração do WinUtil](https://github.com/ChrisTitusTech/winutil/blob/aae45786e58737aa1eb8d6694d20100178a07895/config/tweaks.json). O TR Tweaks reúne 52 preferências de conta, 6 políticas de atividade em segundo plano e 2 controles de proteção separados.

A revisão do Rcn Tweaks Avaliação 5.0.0 foi estática. O [site do Rcn Tweaks](https://rcntweaks.com/) apresenta recursos de monitoramento e jogos. O TR Tweaks implementa uma janela flutuante própria, consulta preferências de jogos e ajusta a prioridade de um processo após confirmação. O executável de terceiros não faz parte do pacote.

| Referência no WinUtil | Implementação |
|---|---|
| Restore Point | Criação com confirmação do identificador no Windows |
| Dark Mode, Hidden Files, Scrollbars e Window Snapping | Cinco ajustes de conta com seleção individual, backup e restauração |
| Display e Game Mode | Seleção opaca, sombras de ícones, Peek e Modo de Jogo automático. O atraso de menu continua em 0 ms |
| Explorer e barra | Tipo geral de pasta sem apagar layouts salvos, extensões, busca e Visão de Tarefas |
| Telemetry e Bing | Preferências de digitação, feedback, busca legada e histórico de abertura de apps |
| Activity e Delivery Optimization | Publicação e envio de atividades e transferências entre PCs |
| Background Apps | Política de execução em segundo plano para apps compatíveis, com aviso sobre notificações |

A validação dos ajustes confere o valor gravado. Para comparar o desempenho, use as medições da Visão geral. As alterações de proteção exigem confirmação individual. Os drivers são gerenciados separadamente na Central de atualizações. Algumas opções de personalização são apenas visuais.

## Cobertura por área

| Área de referência | Disponível no TR Tweaks | Limite |
|---|---|---|
| Início | CPU, RAM, volumes, estimativa de limpeza | Sem pontuação de desempenho |
| FPS Boost | Ajustes de conta, energia, entrada, efeitos e prioridade temporária | Não promete aumento de FPS |
| Limpeza | Discos, apps, caches, temporários, IDEs, shaders, revisão | Sem esvaziar Lixeira automaticamente |
| Memória | Percentual e uso de memória | Sem esvaziar memória em espera ou encerrar apps |
| Rede | Adaptadores, TCP, RSS, Task Offload e DNS por conexão com restauração | Sem alterar rotas de jogo |
| Jogos | Modo de jogo e capturas | Sem editar arquivos de jogos ou trocar prioridade durante partidas |
| Apps | [Desempenho e privacidade para oito aplicativos](docs/apps-privacidade.md), backup e restauração | As preferências de conta, as políticas gerenciadas e os dados essenciais dependem de cada serviço |
| Discos | Espaço livre e saúde do SSD por unidade | Temperatura e desgaste dependem dos dados que o Windows expõe |
| Reparo | Reparos SFC e DISM, análise e limpeza do repositório de componentes | Reparos dependem de privilégios e não têm desfazer |
| Registro | Leitura, revisão e backup das preferências suportadas | Sem remoção genérica de entradas |
| Recuperação | Restauração por ajuste, plano de energia, TCP e DNS | Sem backup do sistema inteiro |

## Os 37 itens do catálogo

Cada linha descreve o tratamento no TR Tweaks. Ajustes de conta e de computador têm confirmações distintas.

| Identificador na referência | Tratamento |
|---|---|
| `disable_hpet` | Sem alteração de relógio ou boot |
| `system_profile_responsiveness` | Sem mudança global de prioridade multimídia |
| `disable_nagle` | Teste DNS disponível, TCP preservado |
| `optimize_keyboard_response` | Atraso e repetição do teclado |
| `disable_mouse_acceleration` | Aceleração e dois limites do mouse |
| `disable_sticky_keys` | Apenas os atalhos, mantendo os demais bits |
| `disable_nic_interrupt_moderation` | Sem gravação em drivers de rede |
| `disable_nic_eee` | Sem mudança de economia do adaptador |
| `system_profile_games` | Sem alteração de prioridade global de jogos |
| `disable_gamebar` | Atalho do controle, sem remover a Game Bar |
| `disable_gamebar_recording` | Preferência de captura de jogos |
| `disable_fse` | Sem sobrescrever a compatibilidade de tela cheia |
| `disable_mpo` | Sem mudança global de composição gráfica |
| `classic_context_menu` | Menu de contexto preservado |
| `enable_taskbar_end_task` | Opção Encerrar tarefa na barra |
| `disable_windows_ai` | Integração legada do Copilot e Cocreator, conforme edição |
| `disable_start_recommendations` | Preferência de recomendações do Iniciar |
| `disable_wpbt` | Sem alteração da tabela de firmware |
| `disable_wu_p2p` | Downloads sem pares |
| `disable_telemetry` | Sem alteração pelo TR Tweaks |
| `disable_advertising_id` | Preferência do ID de publicidade |
| `disable_suggested_content` | Sugestões e instalação de apps sugeridos |
| `disable_bing_websearch` | Sugestões online da busca |
| `disable_lockscreen_ads` | Rotação de imagens e dicas |
| `disable_transparency` | Transparência |
| `disable_animations` | Animações de barra e janela |
| `visualfx_performance` | Preferência de efeitos visuais |
| `disable_office_telemetry` | Preferências de registro e feedback do Office 16 |
| `disable_sysmain` | Sem alteração pelo TR Tweaks |
| `disable_wsearch` | Sem alteração pelo TR Tweaks |
| `disable_usb_selective_suspend` | Planos de energia, sem mudar suspensão USB individual |
| `disable_reserved_storage` | Sem alteração pelo TR Tweaks |
| `dxgi_flip_model` | Jogos em janela no Windows 11 com preservação das demais opções |
| `disable_telemetry_tasks` | Tarefas agendadas preservadas |
| `detailed_bsod` | Sem mudar o comportamento da tela azul |
| `powershell_telemetry_optout` | Preferência do PowerShell 7 para o usuário |
| `disable_cross_device_sync` | Experiências compartilhadas e área de transferência |

## Verificação local

A prioridade é testada em um processo descartável, incluindo a preservação de mudanças externas. O teste de ponto de restauração simula a resposta do Windows e recusa um ponto antigo. O teste opcional do monitor usa os contadores locais e verifica o encerramento da coleta.

As políticas de computador, inclusive os controles de proteção, são testadas em uma chave isolada do usuário. Os testes conferem a restauração e a recusa de configurações externas sem alterar as proteções reais. O teste de Registro usa uma chave temporária exclusiva, grava tipos texto e inteiro, verifica restauração e remove a chave. A leitura dos planos valida a identificação do plano atual. As medições DNS usam 5.000 consultas em cada servidor local de teste, IPv4 e IPv6. A suíte padrão usa arquivos descartáveis, servidores locais e simulações. O teste opcional de energia cria e remove uma cópia inativa sem trocar o plano atual. Não são realizados reparos, mudanças reais nas proteções nem consultas DNS a provedores externos. Consulte os [comandos de teste](CONTRIBUTING.md).
