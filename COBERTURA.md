# CacheVoid e Raul Otimização

Análise estática da [revisão ae6ddb7](https://github.com/Raultrinask/painelraulteste/tree/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa). Consultei o [menu](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/menu.mjs), o [catálogo](https://github.com/Raultrinask/painelraulteste/blob/ae6ddb7c5e8a6bda4e3f5f457a0c99b91667e4fa/src/config/tweaksCatalog.js), scripts e módulos de integração. O instalador e os binários externos não foram executados nem distribuídos. O código do CacheVoid é uma implementação própria em Rust. A análise cobre as funções identificadas no código público, sem validar o instalador ou recursos remotos.

## Cobertura por área

| Área de referência | Disponível no CacheVoid | Limite |
|---|---|---|
| Início | CPU, RAM, volumes, estimativa de limpeza | Sem pontuação de desempenho |
| FPS Boost | Perfis de ajustes por usuário, energia, entrada e efeitos | Não promete aumento de FPS |
| Limpeza | Discos, apps, caches, temporários, IDEs, shaders, revisão | Sem esvaziar Lixeira automaticamente |
| Memória | Percentual e 30 processos por RAM, Monitor de Recursos | Sem esvaziar memória em espera ou encerrar apps |
| Rede | Adaptadores, ping, DNS e limpeza do cache DNS | Sem impor DNS, rotas de jogo ou propriedades do adaptador |
| Jogos | Inventário, capturas e preferência de GPU por executável | Sem editar arquivos de jogos ou trocar prioridade durante partidas |
| Benchmark | CSV do PresentMon, comparação A e B | Sem captura ao vivo ou instalação do PresentMon |
| Componentes | Painéis de recursos opcionais e DirectX | Sem baixar redistribuíveis de terceiros |
| Apps | Caches por app, inicialização e processos | Sem ajustes específicos de cada programa |
| Atualizações | Atalhos para Store e Windows Update | Sem atualização coletiva por WinGet |
| Desinstalação | Painel de aplicativos instalados e análise de espaço | Sem executar desinstaladores silenciosos |
| Apps pré-instalados | Painel de aplicativos e análise de resíduos | Sem remoção em massa de pacotes |
| Discos | Mapa, espaço, consulta TRIM e otimização nativa | Sem modificar reserva ou diagnosticar SMART |
| Drivers | Inventário, dispositivos e atualizações opcionais | Sem instalação direta ou edição de MSI |
| Hardware | Informações do Windows e BIOS | Sem editar firmware ou perfis de RAM |
| Serviços | Lista de serviços ativos e console do Windows | Sem desativação em lote |
| Reparo | SFC e DISM com verificação e reparos separados | Reparos dependem de privilégios e não têm desfazer |
| Registro | Leitura, revisão e backup das preferências suportadas | Sem remoção genérica de entradas |
| Recuperação | Restauração por ajuste, GPU e plano, painéis de proteção e recuperação | Sem backup do sistema inteiro |

## Os 37 itens do catálogo

Cada linha descreve o tratamento no CacheVoid. Um painel nativo abre a interface do Windows para o usuário decidir. Uma preferência disponível grava apenas no perfil atual após confirmação.

| Identificador na referência | Tratamento |
|---|---|
| `disable_hpet` | Sem alteração de relógio ou boot |
| `system_profile_responsiveness` | Sem mudança global de prioridade multimídia |
| `disable_nagle` | Diagnóstico de rede disponível, TCP preservado |
| `optimize_keyboard_response` | Atraso e repetição do teclado |
| `disable_mouse_acceleration` | Aceleração do mouse |
| `disable_sticky_keys` | Painel de acessibilidade, escolha manual |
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
| `disable_wu_p2p` | Painel de Otimização de Entrega |
| `disable_telemetry` | Painel de diagnóstico e privacidade do Windows |
| `disable_advertising_id` | Preferência do ID de publicidade |
| `disable_suggested_content` | Sugestões e instalação de apps sugeridos |
| `disable_bing_websearch` | Sugestões online da busca |
| `disable_lockscreen_ads` | Rotação de imagens e dicas |
| `disable_transparency` | Transparência |
| `disable_animations` | Animações de barra e janela |
| `visualfx_performance` | Preferência de efeitos visuais |
| `disable_office_telemetry` | Preferências de registro e feedback do Office 16 |
| `disable_sysmain` | Consulta de serviços e painel nativo |
| `disable_wsearch` | Consulta de serviços e painel nativo |
| `disable_usb_selective_suspend` | Planos de energia, sem mudar suspensão USB individual |
| `disable_reserved_storage` | Painel de armazenamento, reserva preservada |
| `dxgi_flip_model` | Painel gráfico do Windows, sem forçar DXGI |
| `disable_telemetry_tasks` | Tarefas agendadas preservadas |
| `detailed_bsod` | Sem mudar o comportamento da tela azul |
| `powershell_telemetry_optout` | Preferência do PowerShell 7 para o usuário |
| `disable_cross_device_sync` | Painel da área de transferência, sem política global |

## Verificação local

O teste de Registro usa uma chave temporária exclusiva, grava tipos texto e inteiro, verifica restauração e remove a chave. A leitura dos planos valida a identificação do plano atual. Os cálculos de FPS usam dados sintéticos. Os testes não executam reparos, trocas de plano, alterações reais de GPU, consultas DNS externas ou mudanças permanentes nas preferências do usuário.
