# Histórico de versões

## 2.7.3 · Otimizações de GPU e análise de quadros

**[Baixar TR Tweaks 2.7.3 para Windows x64 (.exe)](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/TRTweaks-2.7.3-x64.exe)** · [SHA-512](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/SHA512.txt)

Agora você pode escolher a GPU de alto desempenho por jogo, conferir qual adaptador está em uso e comparar o tempo dos quadros antes e depois de cada ajuste.

### O que mudou

- **Windows com várias GPUs** — Salve a preferência anterior do executável e escolha alto desempenho. Use o mesmo caminho para restaurar. Reinicie o jogo após a mudança.
- **NVIDIA** — Revise o cache de shaders. O atalho ativa o cache quando desativado e oferece a troca do limite global ilimitado pelo padrão do SDK, preservando limites finitos e arquivos existentes.
- **AMD** — Selecione apenas o Anti-Lag clássico quando o driver confirmar que o Chill está desligado. Em jogos com Anti-Lag 2, prefira a opção do jogo.
- **Intel** — Selecione baixa latência sem Boost em DX9 e DX11. Nas dedicadas, consulte o estado do Resizable BAR quando disponível.
- **Diagnóstico** — Veja a versão do driver, os requisitos do Advanced Shader Delivery e uma amostra de memória dedicada e compartilhada por processo 3D. A entrega de shaders depende também do jogo e da loja.
- **Quadros** — Compare CSVs do PresentMon com tempos de CPU e GPU, contagens por tipo de quadro, FPS exibido e latência de clique quando a captura informar essas métricas.

Os atalhos dos drivers preparam a seleção para revisão antes de aplicar. Os ajustes de driver da AMD e da Intel têm alcance global na GPU selecionada. Os controles de Reflex, DLSS, FSR, XeSS e geração de quadros continuam no jogo ou no driver. O overclock permaneceu inalterado.

**Windows x64 portátil** · Use o executável avulso. O ZIP com a documentação é opcional. Esta versão não tem assinatura Authenticode nem atualização automática. Confira o SHA-512 antes de abrir.

## 2.7.2 · Windows x64

**[Baixar TR Tweaks 2.7.2 para Windows x64 (.exe)](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.2/TRTweaks-2.7.2-x64.exe)** · [SHA-512](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.2/SHA512.txt)

A nova aba **Apps** reúne ajustes de desempenho e privacidade para Brave, Discord, Spotify, Microsoft Edge, Teams, OneDrive, Microsoft 365 e VS Code.

### Um botão para os apps instalados

Clique em **Otimizar tudo** para aplicar os ajustes compatíveis em todos os apps detectados, mesmo que a busca esteja filtrada. O TR Tweaks salva um backup protegido pela conta do Windows, confere cada gravação e mostra o resultado por aplicativo.

![Aba Apps no tema escuro com o botão Otimizar tudo e os ajustes do Brave](https://raw.githubusercontent.com/Thiago-Roqu3/TR-Tweaks/v2.7.2/images/apps.png)

### O que muda

- **Brave e Edge** ganham controles de diagnóstico, uso de memória e atividade em segundo plano.
- **Discord, Spotify e Teams** podem deixar de abrir com o Windows. Abra o app para receber chamadas e notificações.
- **OneDrive** mantém a pausa automática em conexões limitadas e na economia de bateria. A sincronização pode atrasar.
- **Microsoft 365 e VS Code** recebem políticas de diagnóstico ou telemetria nas versões compatíveis.

### O que depende de você

Use **Ctrl + K** e digite o nome do app. A marca **Incluído** identifica os ajustes que o botão tenta aplicar. **Manual** indica que você precisa conferir a preferência no próprio app ou na conta. Alguns serviços continuam enviando dados essenciais, e a organização pode controlar certas opções.

![Tema claro com o guia de privacidade do Discord aberto na seção Uso de dados](https://raw.githubusercontent.com/Thiago-Roqu3/TR-Tweaks/v2.7.2/images/apps-privacidade.png)

Para desfazer, abra **Apps → Restaurar**. Se outro programa mudou um valor depois da aplicação, o TR Tweaks preserva a alteração e informa a pendência. [Consulte as ações e limitações por aplicativo](https://github.com/Thiago-Roqu3/TR-Tweaks/blob/v2.7.2/docs/apps-privacidade.md).

### Download e verificação

Versão estável portátil, sem assinatura Authenticode e sem atualização automática. Compare o SHA-512 do executável com a linha de mesmo nome no manifesto. O ZIP opcional inclui o mesmo executável, as imagens, os guias e as licenças.

## 2.7.1 · Windows x64

**[Baixar TR Tweaks 2.7.1 para Windows x64 (.exe)](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.1/TRTweaks-2.7.1-x64.exe)**

Versão estável portátil, sem assinatura Authenticode e sem atualização automática. Compare o SHA-512 do executável com a linha de mesmo nome no [manifesto](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.1/SHA512.txt). O ZIP opcional reúne o mesmo executável, os guias e as licenças.

### Perfis de CPU e gráficos integrados

Em **Otimização do PC → Avançado → Perfis CPU + iGPU**, escolha Automático, Desempenho, Equilibrado ou Eficiência. Confira o que muda em cada bloco e use **Salvar backup e aplicar**. Para desfazer, volte ao mesmo bloco e selecione **Restaurar backup**.

- Políticas de CPU Intel e AMD com valores separados para tomada e bateria em notebooks reconhecidos. O Windows alterna os valores ao mudar a alimentação. O modo Desempenho pode liberar o limite máximo na tomada.
- Perfis 3D para iGPUs Intel via IGCL e AMD via ADLX. O painel verifica recursos, filtros e conflitos antes de propor ajustes. As opções de driver são globais e persistem até a restauração.
- Leitura dos módulos de RAM e dos processos 3D por adaptador quando os contadores do Windows estão disponíveis. O comparador de quadros também mostra médias de trabalho e espera da CPU e de trabalho da GPU em capturas compatíveis do PresentMon.
- Backup de CPU protegido por DPAPI, conferência das gravações e recuperação em caso de falha. Os controles 3D usam os backups dos respectivos drivers. Restaure antes de trocar de plano ou atualizar o driver.

Os perfis preservam overclock, tensão, boost do processador, limites térmicos, firmware e reserva de memória gráfica. O resultado depende do equipamento e da carga.

## 2.7.0 · Windows x64

**Versão estável portátil** · [Download direto do executável](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.0/TRTweaks-2.7.0-x64.exe) com manifesto SHA-512, sem assinatura digital e sem atualização automática. [Notas originais das 17 prévias](docs/historico-previas.md).

- Interface renovada com tema do Windows, opções claro e escuro, transições leves e opção de reduzir animações.
- Seleção de ajustes por processador, GPU, memória e disco. Exibe o que vai mudar, a estimativa de tempo e a opção de reiniciar após verificar o resultado.
- Dois controles individuais de CPU na tomada em **Otimização do PC → Avançado → CPU**. O usuário pode liberar o limite máximo e habilitar o boost desativado. Cada controle confere o backup, o plano e o estado da bateria. O perfil automático preserva esses controles. O overclock permanece inalterado.
- Proteção dos novos arquivos de preferências, perfis e backups locais com DPAPI da conta do Windows. Conferência de exclusões entre janelas e proteção dos pedidos de administrador.
- Menos consultas repetidas durante a filtragem de pastas e a leitura dos painéis de RAM e PowerShell. Alertas de memória comprometida e pouco espaço em disco.
- Desde a última versão estável, inclui os controles reversíveis de gráficos para GPUs compatíveis, diagnósticos de hardware e rede e os painéis avançados de CPU, RAM, Registro e PowerShell.

**Compatibilidade** · Arquivos antigos continuam legíveis. Ao salvar, o app grava o novo formato protegido. Versões antigas não conseguem ler esses arquivos. Mantenha a mesma conta do Windows e restaure os ajustes antes de voltar a uma versão anterior. Consulte o [guia de proteção e desempenho](docs/protecao-e-desempenho.md).

## 2.6.14 · Preview 1

Abra **Otimização do PC → Avançado**. Os quatro painéis permitem revisar dez ajustes individuais. Cada alteração exige confirmação e salva o estado anterior antes da gravação.

- **CPU** mostra núcleos, grupos de cache, estacionamento e os parâmetros de energia. Permite ativar o Modo de Jogo, permitir a detecção automática e comparar com o plano Equilibrado existente.
- **RAM** acompanha memória disponível, comprometimento, picos e pools do kernel. Consulta módulos e paginação. Permite testar compactação e combinação de páginas separadamente.
- **Registro** audita dez valores e permite desativar a captura de jogos ou reverter os valores 1 de DisablePagingExecutive e LargeSystemCache para 0. A auditoria sinaliza a combinação 3/3 das mitigações de CPU sem alterar proteções.
- **PowerShell** consulta serviços, contadores, eventos WHEA e os seis processos com mais memória privada. Permite testar pré-busca e pré-inicialização de aplicativos.

Use **Restaurar** no cartão correspondente. Os painéis não aplicam ajustes ao abrir, não limpam a RAM, não encerram processos e não alteram o overclock.

## 2.6.13 · Preview 1

Em **Otimização do PC → GPU**, use **Diagnosticar memória e GPUs** para consultar a arquitetura UMA, a memória dedicada, o limite de memória compartilhada, a RAM disponível e o espaço livre no disco do perfil.

- **Radeon integrada e dedicada** ganha um painel ADLX com redução de filtros forçados, Radeon Anti-Lag e Radeon Boost opcionais. O app consulta Chill, FRTC, Enhanced Sync e RSR. Boost pode reduzir a resolução em movimento em jogos compatíveis.
- **Intel integrada e dedicada** ganha controles de nitidez e tesselação adaptativa quando o driver oferece valores reversíveis, além da seleção para reduzir a carga dos filtros.
- **NVIDIA** ganha redução de filtros por aplicativo. NVIDIA e Intel recebem mais opções de limite de FPS, incluindo 40, 48, 72 e 141 FPS quando disponíveis.

Revise a seleção e confirme antes de aplicar. Os backups são separados por adaptador ou perfil e versão do driver. Restaure antes de atualizar o driver. A integração não altera o overclock, o firmware ou a reserva de memória.

As alterações AMD e Intel foram verificadas em simulação. A gravação e a restauração NVIDIA foram testadas em uma RTX 4060.

## 2.6.12 · Preview 1

Os botões **Desempenho**, **Equilibrado** e **Qualidade** substituem a seleção pendente no painel da fabricante. **Limpar seleção** descarta as escolhas pendentes. Confira os valores antes de salvar o backup e aplicar. Para trocar de perfil após aplicar, restaure primeiro o backup original.

| GPU | Desempenho | Equilibrado | Qualidade |
|---|---|---|---|
| NVIDIA | Filtragem de alto desempenho e otimizações anisotrópicas | Filtragem de qualidade com otimizações desligadas | Alta qualidade e bloqueio de LOD negativo |
| Intel | Filtragem de desempenho e ritmo competitivo | Filtragem equilibrada e ritmo sem suavização | Filtragem de qualidade, anisotrópico 16× e suavização máxima do ritmo |
| AMD | Cache de shaders e otimização de texturas | Apenas cache de shaders | Cache de shaders e tesselação 32 |

Na NVIDIA, os três perfis também selecionam o cache de shaders. NVIDIA e Intel pulam valores incompatíveis ou já aplicados. Os ajustes AMD são experimentais e o driver pode ignorá-los. Os perfis não alteram clocks, potência ou ventoinhas. O resultado varia conforme o jogo.

## 2.6.11 · Preview 1

- **Tweaks Intel • Perfil 3D** permite escolher uma GPU integrada ou dedicada compatível e consultar até sete ajustes globais na IGCL. As opções começam em **Manter**.
- A aplicação exige confirmação e salva um backup por GPU e versão do driver. O app relê os valores, tenta reverter falhas parciais e permite retomar uma restauração interrompida.
- Os testes incluíram adaptadores Intel simulados, chaves temporárias do Registro e a detecção em um PC sem GPU Intel. A gravação em hardware Intel físico ainda não foi validada.
- O overclock automático permanece desativado.

## 2.6.10 · Preview 1

- O painel **Tweaks NVIDIA • Perfis 3D** confere o backup novamente após gravar no driver. Se o registro desaparecer durante a aplicação, o app tenta recriá-lo e desfazer os ajustes. Se outro programa substituir o backup, o app preserva o novo registro e informa o conflito.
- Se o Windows falhar ao gravar o backup em disco, o app interrompe a operação antes de salvar o perfil e tenta remover o registro não utilizado.
- Na RTX 4060 com driver 621.47, o teste gravou LOD e FXAA no perfil do Rocket League, releu o backup e restaurou o valor personalizado e a herança. O perfil global e o overclock automático permaneceram inalterados.

## 2.6.9 · Preview 1

- O painel **Tweaks NVIDIA • Perfis 3D** oferece até 15 ajustes no perfil global e 16 por aplicativo. O driver informa quais opções estão disponíveis.
- Os backups separam os perfis e as versões do driver. A restauração preserva a origem dos ajustes, inclusive a herança do perfil global. Um conflito com alterações externas mantém o backup.
- A aplicação exige confirmação, testa a reversão em memória e verifica o resultado em uma nova sessão da NVAPI.
- Os ajustes AMD continuam disponíveis e o overclock automático permanece desativado.

## 2.6.8 · Preview 1

- O painel de GPU inclui 12 ajustes opcionais do Registro para Radeon, com detecção da placa, confirmação e restauração por versão do driver.
- A restauração confere o backup da Radeon selecionada antes de gravar e recupera os ajustes de energia disponíveis mesmo se a subchave UMD ficar inacessível.
- O overclock automático do núcleo e da VRAM e o modo combinado foram desativados. Perfis combinados anteriores permanecem salvos e ficam fora da fila.
- A reaplicação dos perfis de eficiência aguarda pelo menos 15 segundos após a abertura do app e 90 segundos desde o início do Windows. É possível pular a fila naquela entrada. Uma segunda instância não inicia a mesma fila em paralelo.
- Na abertura automática, o progresso e o resultado aparecem acima dos gráficos. A revalidação identifica qual critério de desempenho, consumo ou eficiência impediu a ativação.
- O app confere a entrada de inicialização após gravar ou remover a configuração.
- O diagnóstico local registra cada etapa da última fila, com leituras do driver em placas NVIDIA compatíveis.
- O perfil salva a versão do driver como texto para evitar arredondamentos. Perfis antigos com números inteiros continuam legíveis.
- A fila avisa sobre conflitos com outros controladores antes de solicitar elevação. Nas GPUs NVIDIA com leitura disponível, também identifica divergências de versão do driver.

## 2.6.7 · Preview 1

- Agora é possível salvar a melhor etapa confirmada do modo combinado ou da eficiência automática para cada GPU.
- A opção de reaplicar ao entrar no Windows é individual e vem desativada. A validação ocorre em sequência, com autorização do Windows e monitoramento térmico por GPU.
- A reaplicação verifica a placa, o driver e os limites disponíveis. Falhas e interrupções durante a validação suspendem novas tentativas até a revalidação manual.
- Teste físico de reaplicação na RTX 4060. Validação em AMD e Intel e teste de entrada real no Windows pendentes.

## 2.6.6 · Preview 1

- Automático combinado com overclock de núcleo e VRAM, redução do limite de potência e controle das ventoinhas em placas NVIDIA, AMD e Intel que oferecem os quatro controles.
- Verificação de cálculos Direct3D e memória sob carga, seleção por desempenho por watt e confirmação da melhor combinação antes de ativá-la.
- Restauração independente dos quatro controles ao parar, sair, detectar falha ou ultrapassar o limite térmico. A varredura aguarda a confirmação do limite efetivo de potência antes de subir os clocks.
- Validação em hardware AMD e Intel pendente.

## 2.6.5 · Preview 1

- Eficiência automática para GPUs AMD e Intel integradas e dedicadas compatíveis. A AMD usa o limite percentual do ADLX. A Intel usa o limite sustentado da GPU pelo IGCL.
- O teste Direct3D compara desempenho e consumo, repete a melhor opção e tenta restaurar o limite de fábrica ao encerrar. A medição para aos 72 °C e a proteção da sessão ativa atua aos 78 °C.
- O modo exige telemetria e controle de potência da própria GPU. Não altera os limites de energia da CPU. Validação em hardware AMD e Intel pendente.

## 2.6.4 · Preview 1

- Eficiência automática NVIDIA com comparação de consumo e desempenho sob carga, confirmação do limite escolhido e restauração por sessão.
- Leitura de potência por amostras NVML em GeForce compatível quando o NVIDIA SMI retorna N/A.
- Correção da VRAM GeForce para evitar que o arredondamento de offsets ímpares impeça a restauração. A interface identifica o offset NVML.

## 2.6.3 · Preview 1

- Novos ajustes por sessão para VRAM e ventoinhas em placas compatíveis. AMD usa os modos ADLX e Intel exige suporte explícito do IGCL a valores negativos para undervolt. A integração NVML não oferece undervolt.
- Verificação de memória Direct3D de 32 MiB nas varreduras de VRAM NVIDIA e Intel. A AMD executa o ajuste pelo driver.
- Recursos experimentais. A restauração pode ficar pendente quando o driver exige reinício ou não conclui o ajuste. Veja os limites e as precauções no README.

## 2.6.2 · Preview 1

- Ajuste experimental de núcleo para Intel integrada e dedicada via IGCL e AMD integrada via ADLX, condicionado às capacidades informadas pelo driver. Sem validação física nesses dispositivos.
- Proteções de sessão, confirmação, temperatura e restauração. Na AMD integrada o driver precisa terminar o ajuste antes da restauração.

## 2.6.1 · Preview 1

- GeForce com NVML compatível ganha ajuste automático do núcleo P0 por sessão. Teste interno Direct3D 11, verificação de resultados, monitoramento de temperatura e parada com restauração. Testado na RTX 4060 até +60 MHz com restauração confirmada.
- Monitoramento Intel integrado e dedicado via WDDM em fase experimental. Sem validação física Intel.

## 2.6.0 · Preview 1

- Nova aba GPU com sensores ao vivo, histórico, picos e comparação de médias.
- Ajuste automático via ADLX para Radeon compatível, sujeito à confirmação. Na GeForce, acesso à documentação do NVIDIA App e do MSI Afterburner para o ajuste externo.
- Três políticas individuais do Windows e três ações de manutenção PowerShell. Consulte os efeitos no README.

## 2.5.2 · Preview 1

- DNS compara três amostras por IP em até 16 medições simultâneas. A validação usa dez tentativas por endereço e exige pelo menos nove respostas válidas. O ranking considera também a disponibilidade do DNS secundário.

## 2.5.1 · Segurança

- O canal assinado valida a identidade do publicador e vincula a versão aos hashes. O CI gera uma prévia portátil separada.
- A interface normal solicita elevação por tarefa. As proteções do Windows ficam em Segurança avançada.
- A limpeza pede consentimento para itens manuais em lote e confirmação para itens ocultos.
- Os ajustes registram progresso. Energia e TCP preservam os dados para recuperação.
- Os testes DNS distinguem consulta HTTPS, medição UDP e catálogo antigo.

## 2.5.0 · TR Tweaks

- Novo painel com indicadores de CPU e RAM, atalhos, menu lateral expansível e busca por Ctrl+K.
- A tela de otimização segue o estilo do painel e se adapta à largura da janela.
- Cada disco tem uma entrada própria. A análise do painel considera a unidade selecionada.
- O resultado aparece ao final da limpeza. O aplicativo deixou de registrar novos relatórios de limpeza.
- A reversão fica em **Atualizações → Drivers**. O app mantém os dados necessários para reverter drivers e preserva os arquivos antigos.

## 2.4.1 · TR Tweaks · 27 de dezembro de 2026

- O repositório oficial agora é [Thiago-Roqu3/TR-Tweaks](https://github.com/Thiago-Roqu3/TR-Tweaks). O pacote contém apenas o executável atual, a nova logo e a documentação.
- O instalador usa `%LOCALAPPDATA%\Programs\TR Tweaks\TRTweaks.exe`. Migra o atalho, a entrada de desinstalação e a inicialização padrão de instalações reconhecidas. Preserva o executável anterior como backup.
- Configurações, exclusões e histórico passam para `%LOCALAPPDATA%\TR Tweaks`. Se o destino já existir, os perfis são mantidos separados. As políticas antigas continuam reversíveis.
- Para migrar de versões anteriores, saia pela bandeja e abra `TRTweaks.exe` uma vez. As próximas atualizações são automáticas.

## 2.4.0 · TR Tweaks · 27 de dezembro de 2026

- CacheVoid passa a se chamar **TR Tweaks**. A nova marca aparece no Windows, na bandeja, na tela inicial, na análise, na limpeza e nos indicadores de espera.
- Instalações reconhecidas mantêm os dados locais, a pasta de instalação e as referências de inicialização. O atalho e o nome exibido no Painel de Controle passam a usar a nova marca.
- As atualizações exigem o manifesto SHA-512 e os hashes de ambos os arquivos informados pelo GitHub. O instalador compara o conteúdo antes de abrir a cópia instalada.
- A compilação para distribuição usa CFG, ASLR de alta entropia, DEP, verificação de estouro aritmético e otimização entre módulos. O empacotamento remove símbolos de depuração e verifica caminhos locais.

## 2.3.1 · 27 de dezembro de 2026

- **Ao vivo** ganhou um monitor flutuante de CPU, RAM e atividade 3D, com atualização a cada segundo.
- **Revisar configurações de jogos** mostra quatro preferências e abre cada ajuste para revisão. A prioridade de um jogo aberto pode ser alterada temporariamente após confirmação.
- **Minha conta** oferece cinco opções individuais com backup e restauração para temas, rolagem, encaixe de janelas e arquivos ocultos.
- **Manutenção** permite criar e verificar um ponto de restauração, consultar a integridade da imagem e verificar arquivos do sistema sem iniciar reparos.

## 2.3.0 · 26 de dezembro de 2026

- **Atualizações** identifica placa-mãe, CPU, RAM, GPU e dispositivos. Consulta ofertas do Windows Update para chipset, vídeo, rede, áudio, Bluetooth, USB e armazenamento. A instalação é individual e exige confirmação.
- **Backup e histórico** exportam os drivers OEM atuais antes da troca. A reversão depende do suporte do Windows. Controladores de armazenamento têm confirmação adicional.
- **Hardware** traz orientações AMD e Intel, canais de drivers oficiais e controle reversível de compactação de memória. A quantidade de RAM por si só não altera a configuração.
- **BIOS** identifica versão e fabricante. A consulta automática e a verificação SHA-256 do ZIP começam pela ASUS PRIME B550M-A. O app não grava firmware.
- **Desempenho** inclui comparação de duas rodadas de 30 segundos, médias salvas entre reinicializações, indicadores de saturação, sensores disponíveis e alertas de regressão em CSVs do PresentMon.
- **Discos** mostram interface SATA ou NVMe, firmware e política TRIM ao selecionar uma unidade. Shaders exigem marcação individual.
- **Interface** simplifica os ajustes, remove os menus de perfis e grupos e restaura a logo animada durante a limpeza.

A distribuição continua gratuita, sem licenças de assinatura. A versão inclui as melhorias locais da 2.2.4. O executável não tem assinatura Authenticode. Confira o SHA-256 publicado e consulte o [guia de uso](https://github.com/Thiago-Roqu3/TR-Tweaks#central-de-atualizações).

## 2.2.4 · 26 de dezembro de 2026

- Visão geral com recomendações de hardware e monitoramento de memória comprometida.
- Comparação de CPU e memória em duas rodadas de 30 segundos, com lista de aplicativos por CPU ou memória privada.
- Contagem de eventos do mouse e comparação de capturas do PresentMon com FPS médio, 1% low e p99.
- Caches identificados de shaders passam a exigir seleção individual, inclusive ao usar **Selecionar tudo**.
- Ajustes simplificados, sem menus de perfis ou grupos. Limpeza centralizada com a logo do CacheVoid.

Consulte o [guia de medições](README.md#medições-por-hardware) para conhecer as limitações de cada leitura.

## 2.2.3 · 26 de dezembro de 2026

- **Instalação automática**. Abra o executável uma vez. O CacheVoid instala uma cópia no seu perfil e cria um atalho no menu Iniciar.
- **Atualizações**. Ao abrir sem elevação, o app busca a versão estável no GitHub e valida o tamanho, o formato e o SHA-256 antes de substituir o executável. A nova versão entra em uso na próxima abertura. As opções antigas de atualização foram removidas.
- **Desinstalação**. Saia pela bandeja e escolha **Painel de Controle → Programas e Recursos → CacheVoid → Desinstalar**. A remoção pede confirmação e preserva configurações, histórico e backups. Ajustes aplicados ao Windows continuam em vigor.

Para migrar de versões anteriores, feche a versão antiga pela bandeja e abra o novo `CacheVoid.exe`. Depois, use o atalho do menu Iniciar. A versão estável continua gratuita e sem exigência de chave. O executável não possui assinatura Authenticode.

## 2.2.2 · 26 de dezembro de 2026

- **Discos** reúne os controles de seleção no rodapé da lista. **Desmarcar itens** remove as marcações sem excluir arquivos.
- **Energia** verifica o novo plano pelo identificador do Windows, sem depender do nome exibido ou da atualização imediata da lista de planos. A tela mostra os estados mínimo e máximo da CPU, o limite de estacionamento de núcleos, o boost e a preferência de energia na tomada e na bateria.
- **DNS** oferece uma prévia de cinco consultas por endereço e mede até seis endereços em paralelo. Para aplicar, marque **Completo**, teste o perfil escolhido e confirme a alteração. São necessárias 5.000 tentativas e pelo menos 90% de respostas válidas por IP.

Esta versão continua sem exigência de assinatura. Para atualizar, saia pela bandeja, confira o SHA-256 do download e substitua o executável. Preserve a pasta de dados e os backups. O binário não possui assinatura Authenticode.

## 2.2.1 · 26 de dezembro de 2026

### Desempenho máximo

- **Energia** agora mostra a quantidade de processadores lógicos estacionados e disponíveis, atualizada a cada segundo. A medição usa os dados do Windows.
- **Dynamic Boost Performance - Max** define os estados mínimo e máximo da CPU e os limites de núcleos em 100% na tomada e na bateria. Solicita boost agressivo e prioridade de desempenho nos dispositivos compatíveis.
- **Correção do estacionamento** verifica o limite global de CPMinCores. Se estiver travado em zero, o app informa a correção antes de aplicar e salva o estado anterior para restauração. A alteração pode exigir administrador.
- **Planos anteriores** passam por verificação dos parâmetros. Quando um perfil antigo está incompleto, o app oferece uma nova cópia sem sobrescrever o original.
- **Ajustes** reúne os perfis PC leve e Jogos e resposta em Desempenho máximo. O perfil de limpeza Equilibrada passa a se chamar Padrão e mantém a seleção de categorias.
- **Limpeza** protege as pastas de código-fonte chamadas `src`, inclusive quando contêm módulos com o nome `cache`.
- **Atualizador** tenta novamente por um curto intervalo quando o Windows mantém o executável temporariamente em uso. Backups existentes continuam protegidos.

### Como usar

Saia do CacheVoid pela bandeja, confira o SHA-256 e substitua o executável. Abra **Otimização do PC → Energia**, confirme a ativação e confira os contadores. Para desfazer, use **Restaurar anterior**.

Manter os núcleos disponíveis pode aumentar o consumo, a temperatura e o ruído, sobretudo em notebooks. A frequência efetiva depende da carga de trabalho e dos limites do hardware. As proteções do Windows permanecem independentes do perfil.

## 2.2.0 · 26 de dezembro de 2026

### O que mudou

- **Limpeza** mantém as pastas abertas durante a remoção, confere os arquivos selecionados e preserva itens que surgirem após a revisão.
- **Inicialização** reúne os programas em uma lista com pesquisa. É possível ativar ou desativar entradas compatíveis sem sair do app. Outras aparecem para consulta.
- **Armazenamento** mostra saúde, temperatura e desgaste do SSD ao selecionar a unidade, quando o Windows fornece esses dados.
- **Ajustes e Internet** mantêm os controles visíveis durante a rolagem. Há novos perfis de conta, revisão por grupo, transições e opção para reduzir animações.
- **Energia** oferece o Dynamic Boost Performance com confirmação. O perfil pode aumentar o consumo e a temperatura, inclusive na bateria. É possível reativar o plano anterior.
- **Proteções do Windows** separa VBS e mitigações de CPU dos perfis e da seleção em lote. Alterações exigem administrador, confirmação de risco e reinicialização. Desativar proteções reduz a segurança. O efeito no desempenho depende da CPU e da carga de trabalho.
- **Atualizações** permitem instalação automática opcional ao abrir sem elevação. A verificação confere a origem indicada pelo GitHub, tamanho, formato x64 e SHA-256. Há uma cópia da versão anterior para recuperação.
- **Segurança** reforça a leitura dos dados locais, dos manifestos de aplicativos e a execução de comandos do Windows. O GitHub Actions agora testa em depuração e em release e verifica as dependências no RustSec.

### Como atualizar

1. Saia pelo menu da bandeja. Baixe `CacheVoid.exe` ou o ZIP com a documentação e compare o SHA-256 do download com `SHA256.txt`. Os arquivos não têm assinatura Authenticode.
2. Substitua o executável e mantenha `%LOCALAPPDATA%\CacheVoid` para preservar exclusões, histórico e backups.
3. Confira as preferências antes da primeira limpeza. A exclusão de arquivos é permanente.

As telas Guard, Aplicativos, Analisador, Developer e Gamer foram removidas. Os caches de desenvolvimento continuam na limpeza. Se usava o Guard, revise a entrada de inicialização existente. O Histórico permanece em **Ajustes → Mais opções**.

## 2.1.0 · 26 de dezembro de 2026

- Migração da interface para eframe 0.38.1, incluindo painéis, acessibilidade, bandeja e testes de interação.
- Atualização de walkdir para 3.1.1 e windows-sys para 0.101.0. A análise reutiliza nomes de pastas e continua rejeitando pontos de nova análise. Antes da exclusão, o aplicativo relê os metadados de cada item.
- Atualização de sha2 para 0.11.3. O formato hexadecimal do SHA-256 continua compatível com os backups de ajustes e a verificação dos downloads.
- A árvore de dependências deixa de incluir ttf-parser.

## 2.0.0 · 26 de dezembro de 2026

O CacheVoid 2.0.0 reúne monitoramento do PC, revisão da conexão e limpeza em uma interface renovada. A limpeza continua portátil, funciona offline e pede confirmação antes de excluir arquivos.

### Para quem vem da versão 1

1. Se você usou a aba **GPU** e quer desfazer a preferência de alto desempenho por jogo, restaure-a na v1 antes de atualizar. A v2 não inclui esse editor. A atualização por si só não desfaz preferências do Windows.
2. Encerre o CacheVoid pelo menu da bandeja e substitua o executável. Mantenha a pasta `%LOCALAPPDATA%\CacheVoid` para preservar ajustes, histórico e backups. Se usa o Guard na inicialização, mantenha o caminho do executável ou reconfigure o atalho.
3. Abra **Ajustes → Mais opções** para encontrar Aplicativos, Analisador, Developer, Gamer, Histórico e Guard. Temporários, navegadores e desenvolvimento continuam acessíveis pela bandeja.

### O que mudou na interface

- **Início** ganhou uma ilustração animada baseada na logo, estimativa de limpeza em destaque, barras por aplicativo e indicador de ocupação que muda de cor quando falta espaço. Passe o cursor sobre o histórico para consultar uma medição por vez.
- **Navegação** tem destaque da página ativa e transições entre telas, abas, filtros e seleções. Em **Ajustes**, ative **Reduzir animações** e clique em **Salvar ajustes** no topo.
- **Ajustes e Guard** usam interruptores com texto que pode ocupar mais de uma linha. Perfis, idiomas, agendas e filtros ganharam seleção visual. As telas de aplicativos, histórico e manutenção receberam cabeçalhos e agrupamentos.
- **Limpeza** usa ícones de categoria no título, destaque das linhas selecionadas e transição no gráfico de itens reconhecidos e de revisão manual. A confirmação de exclusão continua obrigatória.
- Foram revistos alinhamento, contraste, espaçamento, tamanhos de letra e textos em português, inglês e espanhol. Nomes compridos de provedores podem ser consultados com o cursor. Algumas mensagens técnicas ainda seguem o idioma do sistema ou aparecem em português.

### Otimização do PC

A navegação fica visível ao rolar. Cada aba mantém sua posição.

| Aba | O que você encontra |
| --- | --- |
| **Visão geral** | Gráficos de CPU e memória com até 60 amostras, consulta de valores com o cursor, espaço livre por unidade e atalhos para o Gerenciador de Tarefas, inicialização e energia. |
| **Internet → Conexão** | Velocidade do link local, erros de recepção e transmissão por adaptador e revisão da janela automática TCP, RSS e Task Offload. |
| **Internet → DNS** | Escolha da conexão, IPv4 ou IPv6, busca por nome ou IP, comparação por perfil ou por filtro, aplicação e restauração. |
| **Ajustes** | A antiga aba Ajustes reversíveis agrupa 27 preferências. Identifica valores já aplicados e mostra os detalhes técnicos na revisão. |
| **Energia** | Exibe o plano ativo e o anterior. A lista genérica foi substituída pela ativação do Dynamic Boost Performance, quando há exatamente um plano instalado com esse nome. É possível restaurar o plano anterior. |
| **Manutenção** | Análise do espaço dos componentes do Windows e limpeza de versões substituídas via DISM, além da limpeza de cache DNS e dos reparos SFC e DISM que já existiam. |

**Quatro novas preferências** permitem abrir submenus com 0 ms de atraso, mostrar só o contorno ao arrastar janelas, ocultar o painel inicial da Game Bar e desligar a personalização baseada em dados de diagnóstico. O backup é individual. Se você testou uma compilação intermediária com 200 ms, restaure esse ajuste antes de aplicar 0 ms.

**Abas removidas** incluem Diagnósticos, Windows, Benchmark FPS e GPU. Saíram os relatórios avulsos de processos, hardware, BIOS, drivers, serviços, rede, TRIM e integridade, o ping, a lista de atalhos de sistema, a comparação de CSVs do PresentMon e a preferência de GPU por executável.

### Como funcionam os testes de rede

- O teste de três consultas para três servidores IPv4 da v1 foi substituído por um catálogo local de **75 perfis e 146 IPs distintos** nas categorias Padrão, Família e Seguro. Os endereços vieram do DnsJumper.ini de 2023. Verifique se o provedor ainda é confiável e mantém a filtragem desejada. O DNS Jumper não precisa ser instalado.
- Cada rodada faz **5.000 tentativas por IP** para `example.com` via UDP 53, alternando os endereços e limitando o total a uma consulta por segundo. Reserve ao menos 1 h 23 min e 20 s por IP. Comece por um perfil. É possível acompanhar e cancelar.
- A comparação considera respostas válidas e a mediana do servidor primário. Para aplicar, cada IP do perfil precisa completar a rodada com pelo menos 90% de respostas válidas. A troca exige confirmação e guarda a configuração anterior por adaptador e protocolo.
- Os ajustes TCP e de processamento de pacotes são globais. O aplicativo confere os valores antes de alterar, salva um backup e verifica o resultado. Mudanças podem exigir administrador e interromper a conexão. A velocidade do link local não mede a velocidade da operadora.

### Cuidados e melhorias técnicas

- A leitura dos backups de preferências agora tem limite de tamanho e rejeita textos incompatíveis. O DNS valida o identificador aleatório, a pergunta e a resposta antes de registrar a medição.
- A interface utiliza os ícones de sistema nas categorias e dispensa três imagens antigas. O número da versão também aparece nas propriedades do executável no Windows.
- Energia pode aumentar consumo e temperatura. A limpeza de componentes e os reparos exigem administrador e não têm desfazer pelo aplicativo. Não há garantia de aumento de FPS, velocidade ou espaço recuperado.
- Validação local em Windows x64 com 55 testes, incluindo consultas DNS em servidores locais IPv4 e IPv6. Os testes não trocaram o DNS ou o plano de energia do PC nem executaram reparos reais.

[Comparar todo o código da v1.0.0 com a v2.0.0](https://github.com/Thiago-Roqu3/TR-Tweaks/compare/v1.0.0...v2.0.0)

## 1.0.0

Primeira versão pública para Windows x64.

- Análise por disco e por aplicativo, com perfis de limpeza e exclusões persistentes.
- Seleção com filtros, revisão de caminhos e confirmação de exclusão permanente.
- Histórico de espaço livre, mapa de pastas e comparação de arquivos por tamanho e SHA-256.
- Diagnósticos, preferências reversíveis por usuário, planos de energia e comparação de capturas do PresentMon.
- Monitoramento opcional pelo Guard. O modo de bandeja adia o carregamento da interface até a primeira abertura.
- Interface em português, inglês e espanhol. Alguns erros técnicos seguem o idioma do Windows ou permanecem em português.

### Limites conhecidos

O reconhecimento de cache usa regras de caminho e nome. Feche os aplicativos antes de limpar. Caches de desenvolvimento podem exigir novos downloads. A restauração de ajustes não recupera arquivos excluídos e não reverte reparos do Windows. A comparação de FPS exige dois arquivos CSV externos. Consulte [a cobertura funcional](COBERTURA.md) para mais detalhes.
