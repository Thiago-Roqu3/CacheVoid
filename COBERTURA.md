# CacheVoid e Raul Otimização

Análise estática da [revisão ae6ddb7](https://github.com/Raultrinask/painelraulteste/tree/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa). Consultei o [menu](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/menu.mjs), o [catálogo](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/tweaksCatalog.js), scripts e módulos de integração. O instalador e os binários externos não foram executados nem distribuídos. O código do CacheVoid é uma implementação própria em Rust. A análise cobre as funções identificadas no código público, sem validar o instalador ou recursos remotos.

## Cobertura por área

| Área de referência | Disponível no CacheVoid | Limite |
|---|---|---|
| Início | CPU, RAM, volumes, estimativa de limpeza | Sem pontuação de desempenho |
| FPS Boost | Perfis de ajustes por usuário, energia, entrada e efeitos | Não promete aumento de FPS |
| Limpeza | Discos, apps, caches, temporários, IDEs, shaders, revisão | Sem esvaziar Lixeira automaticamente |
| Memória | Percentual e uso de memória | Sem esvaziar memória em espera ou encerrar apps |
| Rede | Adaptadores, TCP, RSS, Task Offload e DNS por conexão com restauração | Sem alterar rotas de jogo |
| Jogos | Modo de jogo e capturas | Sem editar arquivos de jogos ou trocar prioridade durante partidas |
| Apps | Caches por app, inicialização e processos | Sem ajustes específicos de cada programa |
| Discos | Mapa e espaço disponível | Sem modificar reserva ou diagnosticar SMART |
| Reparo | Reparos SFC e DISM, análise e limpeza do repositório de componentes | Reparos dependem de privilégios e não têm desfazer |
| Registro | Leitura, revisão e backup das preferências suportadas | Sem remoção genérica de entradas |
| Recuperação | Restauração por ajuste, plano de energia, TCP e DNS | Sem backup do sistema inteiro |

## Os 37 itens do catálogo

Cada linha descreve o tratamento no CacheVoid. Um painel nativo abre a interface do Windows para o usuário decidir. Uma preferência disponível grava apenas no perfil atual após confirmação.

| Identificador na referência | Tratamento |
|---|---|
| `disable_hpet` | Sem alteração de relógio ou boot |
| `system_profile_responsiveness` | Sem mudança global de prioridade multimídia |
| `disable_nagle` | Teste DNS disponível, TCP preservado |
| `optimize_keyboard_response` | Atraso e repetição do teclado |
| `disable_mouse_acceleration` | Aceleração do mouse |
| `disable_sticky_keys` | Sem alteração pelo CacheVoid |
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
| `disable_wu_p2p` | Sem alteração pelo CacheVoid |
| `disable_telemetry` | Sem alteração pelo CacheVoid |
| `disable_advertising_id` | Preferência do ID de publicidade |
| `disable_suggested_content` | Sugestões e instalação de apps sugeridos |
| `disable_bing_websearch` | Sugestões online da busca |
| `disable_lockscreen_ads` | Rotação de imagens e dicas |
| `disable_transparency` | Transparência |
| `disable_animations` | Animações de barra e janela |
| `visualfx_performance` | Preferência de efeitos visuais |
| `disable_office_telemetry` | Preferências de registro e feedback do Office 16 |
| `disable_sysmain` | Sem alteração pelo CacheVoid |
| `disable_wsearch` | Sem alteração pelo CacheVoid |
| `disable_usb_selective_suspend` | Planos de energia, sem mudar suspensão USB individual |
| `disable_reserved_storage` | Sem alteração pelo CacheVoid |
| `dxgi_flip_model` | Sem alteração pelo CacheVoid |
| `disable_telemetry_tasks` | Tarefas agendadas preservadas |
| `detailed_bsod` | Sem mudar o comportamento da tela azul |
| `powershell_telemetry_optout` | Preferência do PowerShell 7 para o usuário |
| `disable_cross_device_sync` | Sem alteração pelo CacheVoid |

## Verificação local

O teste de Registro usa uma chave temporária exclusiva, grava tipos texto e inteiro, verifica restauração e remove a chave. A leitura dos planos valida a identificação do plano atual. As medições DNS usam 5.000 consultas em cada servidor local de teste, IPv4 e IPv6. Os testes não executam reparos, trocas de plano, consultas DNS externas ou mudanças permanentes nas preferências do usuário.
