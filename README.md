<div align="center">
  <img src="images/TR.png" width="104" alt="Logo do TR Tweaks">
  <h1>TR Tweaks</h1>
  <p>Limpeza de caches, inicialização e ajustes do Windows em um aplicativo portátil para Windows x64.</p>
  <p>
    <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/Thiago-Roqu3/TR-Tweaks?style=flat-square&color=63e1f3&label=vers%C3%A3o"></a>
    <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/actions/workflows/windows.yml"><img alt="Testes no Windows" src="https://github.com/Thiago-Roqu3/TR-Tweaks/actions/workflows/windows.yml/badge.svg"></a>
    <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-6479f4?style=flat-square">
    <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-bb9aff?style=flat-square">
  </p>
  <p><strong><a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/TRTweaks-2.7.3-x64.exe">Baixar TR Tweaks 2.7.3 (.exe)</a></strong> · <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest">Versões e checksums</a> · <a href="SECURITY.md">Segurança</a> · <a href="CONTRIBUTING.md">Contribuir</a></p>
</div>

O TR Tweaks é um aplicativo portátil para Windows x64 feito em Rust. Analise o espaço ocupado pelos caches, revise arquivos antes de excluir e ajuste o desempenho e a privacidade dos seus apps.

**Novidades da [versão 2.7.3](CHANGELOG.md)** · [Central de atualizações](#central-de-atualizações) · [Comparar desempenho](#medições-por-hardware). [Como atualizar](#como-atualizar) · [Primeira limpeza](#primeira-limpeza) · [Otimização do PC](#otimização-do-pc) · [Dados e atualizações](#dados-locais-e-atualizações)

## GPU · Ajustes por jogo e análise de quadros

Em **Otimização do PC → GPU → Otimizações avançadas de GPU**, clique em **Diagnosticar memória e GPUs** com o jogo aberto. Veja qual adaptador aparece ao lado do PID, a atividade 3D e os contadores de memória. Em notebooks híbridos, use **GPU de alto desempenho por jogo** para revisar a preferência de um executável, salvar backup e restaurar depois.

Os painéis de driver oferecem atalhos para o cache de shaders na NVIDIA, o Anti-Lag clássico na AMD e a baixa latência na Intel. A tela mostra o que será alterado antes de aplicar. Consulte o [guia de GPU](docs/gpu-jogos.md) para conferir o alcance de cada escolha, a compatibilidade e como desfazer.

Em **Visão geral → Quadros**, compare duas capturas do mesmo jogo. A tela separa as linhas de quadros gerados identificadas pelo PresentMon do cálculo de tempo por quadro e mostra o FPS exibido quando houver dados suficientes.

![Comparação de quadros com duas capturas simuladas, sem medições de desempenho real](images/gpu-quadros.png)

*Exemplo com dados simulados para demonstrar a leitura dos CSVs. Os resultados variam com o jogo e o hardware.*

## Apps · Desempenho e privacidade

Abra **Apps → Otimizar tudo** para aplicar os ajustes compatíveis nos aplicativos detectados. A busca e os filtros só mudam os guias exibidos. O botão sempre considera todos os apps.

![Aba Apps em tema escuro com os ajustes de memória, segundo plano e privacidade do Brave](images/apps.png)

- **Incluído** identifica uma ação automática. O Windows pode pedir autorização para gravar políticas. Desativar a inicialização de apps pode atrasar chamadas e notificações.
- **Manual** abre instruções para escolhas de conta ou recursos que dependem de como você usa o aplicativo.
- **Restaurar** aparece quando há backup. O TR Tweaks confere os valores gravados e preserva alterações externas.

<details>
<summary>Ver o guia de privacidade do Discord no tema claro</summary>

![Guia de uso de dados do Discord com o filtro Privacidade ativo](images/apps-privacidade.png)

</details>

Consulte o [guia dos oito aplicativos](docs/apps-privacidade.md) para conferir as ações, os efeitos e os limites da redução de telemetria.

## Painéis avançados

### Perfis CPU + iGPU · 2.7.1

Abra **Otimização do PC → Avançado → Perfis CPU + iGPU**. A análise é local. Escolher um modo recalcula a prévia. Use **Salvar backup e aplicar** no bloco desejado. O plano de energia, cada driver e as opções de jogos da conta têm restaurações independentes.

| Modo | CPU na tomada | iGPU compatível |
|---|---|---|
| Automático | Em notebook ou com iGPU, EPP 25. Nos demais PCs, reduz EPP para até 15. | Revê filtros forçados e considera Anti-Lag na tomada em Radeon compatível. |
| Desempenho | EPP 10 com iGPU ou 0 nos demais PCs. Pode liberar o teto de 100% e aumentar consumo e calor. | Pode selecionar baixa latência na Intel ou Anti-Lag e Radeon Boost na AMD, na tomada. Boost pode reduzir a resolução em movimento. |
| Equilibrado | EPP 35. Mantém o teto atual. | Filtragem equilibrada na Intel e redução de filtros forçados. |
| Eficiência | EPP de pelo menos 60. Mantém o teto atual. | Reduz filtros forçados e evita ativar baixa latência e resolução dinâmica. |

Os valores são pontos de partida do TR Tweaks. O [EPP](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfenergypreference) indica a preferência por economia em plataformas compatíveis. A prévia inclui EPP apenas se o plano oferecer o parâmetro com gerenciamento autônomo habilitado. Firmware e políticas do fabricante podem limitar o efeito.

- **CPU** · Reduz o mínimo solicitado a no máximo 5%. Em CPUs com duas classes, considera também a classe 1 e permite ao Windows voltar a escolher núcleos quando a política restringe a execução a uma classe na tomada. Consulte as políticas de [tarefas longas](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configuration-for-hetero-power-scheduling-schedulingpolicy) e [curtas](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configuration-for-hetero-power-scheduling-shortschedulingpolicy). Preserva o estacionamento, o boost e a afinidade dos aplicativos.
- **Notebook** · O Windows alterna automaticamente entre tomada (AC) e bateria (DC) no plano ativo. Em bateria, o teto é preservado e o EPP fica em pelo menos 65 ou 80 no modo Eficiência. Em desktop, os novos perfis preservam todos os valores de bateria.
- **Gráficos** · Requer iGPU confirmada no Direct3D e no driver. Os ajustes de driver têm alcance global e persistem ao desconectar a fonte. Feche jogos e outros editores antes de aplicar. O perfil não altera FPS máximo, BIOS, tensão, overclock, reserva UMA, XeSS ou FSR. Configure o escalonamento dentro do jogo.
- **Verificação** · Abra **Memória e uso 3D por processo** e atualize com o jogo aberto. A amostra apresenta até cinco processos por atividade 3D. Confira o PID no Gerenciador de Tarefas. Um traço indica leitura indisponível. A quantidade de módulos não comprova quantos canais estão ativos. Em **Quadros**, compare a mesma cena. Os tempos opcionais de CPU e GPU aparecem quando todas as linhas válidas da captura contêm a métrica.
- **Restauração** · No mesmo bloco, escolha **Restaurar backup**. A CPU usa DPAPI da conta e confere o identificador do plano. Em caso de conflito, reative o plano indicado e confira mudanças externas. Os perfis 3D compartilham os backups dos painéis Intel e AMD. Restaure antes de atualizar o driver ou de iniciar outro perfil. Uma falha de verificação pode manter o backup para recuperação.

### Seleção por hardware · 2.7.0

Em **Otimização do PC → Avançado → Selecionar recomendados**, confira o hardware, o destino de cada ajuste e o tempo estimado. Desmarque o que deseja manter ou use **Selecionar todos** para marcar novamente as recomendações. **Salvar e aplicar** cria backups individuais. **Reiniciar o Windows agora** aparece após o lote ser verificado. Salve os documentos antes de reiniciar. Aplicativos abertos podem impedir o reinício.

O tempo é uma estimativa local por tipo de operação, sem contar confirmações e inicialização. A seleção usa critérios conservadores, sem promessa de ganho de FPS.

- **CPU** · Modo de Jogo e detecção em Windows 10 2004 ou superior. Em processadores híbridos e Ryzen 9 X3D com vários grupos de cache, o plano Equilibrado é candidato se o plano atual solicitar 100% dos processadores disponíveis na tomada. O plano Equilibrado local pode ter sido personalizado.
- **GPU** · [Otimização em janela](https://support.microsoft.com/en-us/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11) para DX10/11 em Windows 11 22H2 ou superior com adaptador AMD, Intel ou NVIDIA reconhecido. Não grava perfis de driver globais.
- **RAM** · Compactação acima de 8 até 16 GiB instalados, ou até 24 GiB quando há uma GPU com memória unificada. O limite inferior preserva a possibilidade de restaurar pelo app. Os painéis avançados só alteram MMAgent com o SysMain ativo e em modo automático, pois uma ativação pode mudar o serviço e outros recursos de memória.
- **Armazenamento** · [Pré-busca de aplicativos](https://learn.microsoft.com/en-us/powershell/module/mmagent/enable-mmagent) só para HDD saudável identificado no volume do Windows, SysMain ativo, ao menos 8 GiB de RAM e 10 GiB livres. SSDs mantêm a manutenção atual. Não há exclusão de arquivos.

O aplicativo preserva ajustes já ativos e backups anteriores. Se houver falha, o lote para e os ajustes já verificados permanecem aplicados. Para desfazer, abra o cartão correspondente em CPU, RAM, Registro ou PowerShell e use **Restaurar**. O lote não altera overclock, segurança ou gravação de jogos.

### Controles individuais

Abra **Otimização do PC → Avançado**. Os quatro painéis permitem revisar treze ajustes individuais, incluindo a otimização em janela na aba Registro. Cada alteração exige confirmação e salva o estado anterior antes da gravação.

- **CPU** mostra núcleos, grupos de cache, estacionamento e os parâmetros de energia. Permite ativar o Modo de Jogo, permitir a detecção automática e comparar com o plano Equilibrado existente. Os controles individuais de limite máximo e boost atuam somente na tomada e ficam fora da seleção automática. Podem aumentar consumo e temperatura. Para restaurar, selecione o mesmo plano.
- **RAM** acompanha memória disponível, comprometimento, picos e pools do kernel. Consulta módulos e paginação. Permite testar compactação e combinação de páginas separadamente.
- **Registro** audita dez valores e permite desativar a captura de jogos ou reverter os valores 1 de DisablePagingExecutive e LargeSystemCache para 0. A auditoria sinaliza a combinação 3/3 das mitigações de CPU sem alterar proteções.
- **PowerShell** consulta serviços, contadores, eventos WHEA e os seis processos com mais memória privada. Permite testar pré-busca e pré-inicialização de aplicativos.

Use **Restaurar** no cartão correspondente. Os painéis não aplicam ajustes ao abrir, não limpam a RAM, não encerram processos e não alteram o overclock.

### Como comparar e desfazer

1. Confira os valores atuais. O traço indica ausência e a interrogação indica que não foi possível consultar. Em CPU, AC e DC correspondem à tomada e à bateria. LLC indica grupos de cache do último nível informados pelo Windows. O número de grupos não basta para identificar qual chiplet tem 3D V-Cache.
2. Escolha **Revisar** e confira o destino. Use **Salvar e aplicar**. Para ajustes que afetam todos os usuários, confirme como administrador na mesma conta. Quando o Windows restringe até a consulta do MMAgent, **Revisar como administrador** mostra o estado no diálogo elevado antes da gravação.
3. Reinicie quando indicado e use **Atualizar**. Compare a mesma cena em **Quadros**, observando o p99 em ms e o 1% low. A pré-busca deve ser avaliada pelo tempo de abertura. O efeito depende de compatibilidade, SysMain e carga do computador. Não há ganho de FPS garantido.
4. Para desfazer, use **Restaurar** e confirme. Se um valor for incompatível ou o plano ativo tiver sido trocado por outro, o aplicativo interrompe a operação. Se já voltou ao estado original, a restauração pode apenas concluir o backup pendente. Após uma falha, consulte novamente antes de repetir.

Modo de Jogo e captura compartilham os backups de **Ajustes**. O plano Equilibrado é ativado por inteiro, incluindo bateria e suspensão, sem editar o perfil. O identificador anterior fica em `advanced-balanced-v1.json` na pasta de dados local. Restaure antes de mudar de plano em **Energia**. Os seis ajustes de administrador guardam o estado anterior em `HKLM\SOFTWARE\TR Tweaks\Advanced\v1`. Para a compactação, use o mesmo painel para aplicar e restaurar. O teste exige mais de 8 GiB instalados e a desativação requer ao menos 20% de RAM disponível.

O monitor de RAM usa [GetPerformanceInfo](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information) mesmo com contadores indisponíveis. Os extremos locais são medidos enquanto a página está visível. O pico desde a inicialização vem do Windows. Módulos, paginação e o relatório PowerShell são atualizados sob consulta. O relatório limita os eventos de hardware aos últimos sete dias e exibe 100+ ao atingir o limite. Um serviço de eventos parado impede a consulta.

Referências técnicas para [Modo de Jogo e agendamento Intel](https://www.intel.com/content/www/us/en/developer/articles/guide/12th-gen-intel-core-processor-gamedev-guide.html), [desempenho em Ryzen](https://gpuopen.com/learn/ryzen-performance/), [MMAgent](https://learn.microsoft.com/en-us/powershell/module/mmagent/enable-mmagent), [MMCSS](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service) e [paginação](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/introduction-to-the-page-file).

## Como atualizar

**TR Tweaks 2.7.3 para Windows x64** · Esta versão estável é portátil, sem assinatura Authenticode e sem atualização automática. O download é manual. O aplicativo usa os dados do perfil atual do Windows.

1. [Baixe o executável para Windows x64](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/TRTweaks-2.7.3-x64.exe) e salve-o na pasta em que deseja usar o aplicativo.
2. Para conferir o download, execute `Get-FileHash .\TRTweaks-2.7.3-x64.exe -Algorithm SHA512` no PowerShell nessa pasta. Compare com a linha `TRTweaks-2.7.3-x64.exe` do [manifesto SHA-512](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/SHA512.txt). Em caso de divergência, interrompa o uso.
3. Feche a versão anterior pela bandeja e abra `TRTweaks-2.7.3-x64.exe` diretamente, sem elevação. Recursos administrativos pedem autorização quando necessário. O atalho da instalação anterior continua abrindo a versão anterior.

Consulte as [notas das 17 prévias](docs/historico-previas.md) para conhecer o histórico anterior à versão estável.

Consulte [proteção de dados e ajustes de desempenho](docs/protecao-e-desempenho.md) antes de alternar entre versões. As novas gravações de preferências e backups em arquivo usam a proteção da conta do Windows. Versões antigas não leem esse formato. Arquivos antigos são convertidos apenas na próxima gravação.

O perfil fica em `%LOCALAPPDATA%\TR Tweaks`. Na primeira abertura, o aplicativo move o perfil antigo inteiro se o destino ainda não existir. Caso as duas pastas existam, ele usa a nova e preserva a anterior separadamente. Não apague os backups enquanto precisar reverter ajustes.

**Atualizando da v1?** [Veja o que mudou na v2.0.0](CHANGELOG.md) e confira a orientação sobre preferências de GPU antes de atualizar. Para diminuir o movimento da interface, abra **Ajustes → Reduzir animações → Salvar ajustes**.

## Como começar

O executável funciona sozinho. Para removê-lo, feche o aplicativo pela bandeja e exclua apenas o arquivo que baixou. Preserve os arquivos do perfil enquanto precisar restaurar os ajustes.

| Quero… | Onde começar |
|---|---|
| Otimizar os aplicativos instalados | **Apps** → **Otimizar tudo** |
| Limpar caches de navegadores e IDEs | **Início** → **Revisar e limpar** |
| Proteger arquivos ou pastas | **Ajustes** → **Exclusões** |
| Consultar a saúde de um SSD | Selecione a letra da unidade na barra lateral |
| Gerenciar programas ao entrar no Windows | **Otimização do PC** → **Inicialização** |
| Ver CPU, memória e energia | **Otimização do PC** |
| Conferir o resultado de uma limpeza | A tela da unidade mostra o resumo e as falhas ao concluir a operação. |

> [!WARNING]
> A exclusão é permanente e não passa pela Lixeira. **Marcar visíveis** exige marcar **Manuais** para incluir itens de revisão manual. Caches identificados como **Shaders · individual** exigem marcação direta. Apagá-los pode causar travadas temporárias durante a recompilação. As seleções de outros filtros continuam marcadas. Confira os caminhos na tela de confirmação.

## Primeira limpeza

1. Abra **TRTweaks-2.7.3-x64.exe**. O painel mostra a unidade em análise. Em **Armazenamento**, selecione a letra para mudar de unidade. Feche os aplicativos que pretende limpar.
2. Abra **Ver itens do disco** ou clique na unidade na barra lateral. A bandeja também oferece atalhos para temporários, navegadores e desenvolvimento.
3. Para uma seleção conservadora, use **Marcar reconhecidos**. **Marcar visíveis** preserva os shaders. A opção **Manuais** vale para uma seleção em lote. A revisão exige confirmação separada para itens ocultos pelo filtro.
4. Clique em **Revisar seleção**. Confira os caminhos, desmarque tudo que deseja manter e confirme a exclusão permanente. Só então pressione **Excluir permanentemente**.

A análise ignora pastas de código chamadas `src`. Uma pasta com cache no nome pode conter trabalho pessoal. O reconhecimento por nome, caminho e processo é uma estimativa. Mantenha backups. A validação pode rejeitar arquivos em uso ou alterados. Pastas parcialmente removidas podem gerar uma falha. A variação de espaço livre também depende de outras gravações no disco.

## Central de atualizações

Abra **Atualizações** no menu lateral. A consulta inicial identifica sistema, placa-mãe, processador, memória, BIOS e dispositivos presentes. **Reler PC** refaz o inventário. As novas versões do TR Tweaks ficam na [página de versões](https://github.com/Thiago-Roqu3/TR-Tweaks/releases).

| Área | Como usar |
| --- | --- |
| Visão geral | Confira dispositivos com problemas e os canais oficiais AMD, Intel, NVIDIA e do fabricante do PC. Game Ready e Studio indicam o canal a escolher no NVIDIA App. |
| Drivers | Busque por nome, classe, INF ou ID. Use **Buscar drivers** para consultar o catálogo configurado no Windows. Confira fornecedor, tamanho e hardware antes de revisar um pacote. |
| Hardware | Confira módulos de RAM, versão do firmware e recomendações para a CPU. A compactação é uma escolha experimental com confirmação. |

### Instalação e recuperação

A busca depende do serviço Windows Update e das políticas do computador. O catálogo pode omitir versões disponíveis no site do fabricante. Um resultado vazio significa que a consulta não encontrou ofertas elegíveis. Use o canal do fabricante para pacotes completos de chipset e recursos específicos de vídeo.

1. Salve seu trabalho. Abra normalmente. O Windows solicita elevação por operação na mesma conta. Revise o dispositivo na janela administrativa. Escolha um pacote por vez. Pacotes beta, firmware e instaladores que exigem interação ficam fora da instalação pelo app. Licenças pendentes devem ser revistas no Windows.
2. O TR Tweaks confere de novo a identidade e revisão da oferta. Controladores de armazenamento exigem confirmação adicional. Se não conseguir exportar os pacotes OEM atuais, a operação para antes da instalação. A cópia fica em uma pasta **TRTweaks-Backup-…** em Arquivos de Programas.
3. O Windows Update baixa, valida e instala. Aguarde a conclusão sem fechar o aplicativo. Reinicie quando indicado e confira a versão e o dispositivo. Se houver falha parcial, use **Reler PC** antes de repetir.
4. Em **Drivers**, abra **Reverter driver** quando disponível. **Reverter pelo Windows** solicita o pacote anterior disponível no sistema. A reversão depende do driver e do Windows. O arquivo exportado não é aplicado à força. Para armazenamento, casos sem reversão e dispositivos não reconhecidos, siga a recuperação do fabricante. Mantenha também um backup dos seus arquivos.

### Memória e BIOS

A compactação continua no estado atual até a confirmação. O teste de desativação exige mais de 8 GiB instalados e ao menos 20% livres no momento da verificação. Esses limites são critérios do aplicativo. Desativar a compactação pode aumentar a paginação. Para desfazer, escolha a ação inversa. A configuração do arquivo de paginação permanece intacta.

A comparação automática de BIOS e o download de ZIP com verificação SHA-256 atendem inicialmente à **ASUS PRIME B550M-A** com identificação exata. Para as demais placas, confira manualmente o modelo e a revisão na página oficial do fabricante. Não use arquivos de variantes parecidas. O TR Tweaks não extrai nem grava firmware. Preserve a chave de recuperação do BitLocker antes de alterações no UEFI.

### Medindo o resultado

Em **Otimização do PC → Visão geral → Comparar**, use **Salvar A** antes de atualizar e **Carregar A** depois da reinicialização. O app guarda as médias locais sem nomes de processos. O painel mostra indícios de saturação da CPU, GPU 3D e disco conforme a disponibilidade dos contadores do Windows. Leituras NVIDIA ao final da rodada dependem do driver. Uma amostra isolada não identifica a causa de um gargalo.

Em **Quadros**, uma piora superior a 5% no FPS médio, no 1% low ou no p99 gera um alerta. Repita a mesma cena antes de decidir pela reversão. Para consultar SSD, firmware, desgaste, interface, temperatura, espaço livre e política de TRIM, selecione a unidade no menu lateral. O botão de manutenção abre o utilitário do Windows.

## Otimização do PC

### GPU e ajuste automático

Abra **Otimização do PC → GPU**. A tela mantém até 120 leituras por placa e fonte enquanto está visível. **Pausar** congela a leitura. **Zerar picos** limpa o histórico. Selecione **Salvar referência** com 15 amostras e repita a mesma carga para comparar as próximas médias. Os números com sinal indicam a média recente menos a referência. Trocar de placa ou de fonte limpa a comparação. Tudo fica em memória.

O TR Tweaks usa a interface pública de monitoramento do MSI Afterburner (MAHM v2) em modo de leitura. O MSI fornece também FPS e tempo de quadro globais quando esses sensores estão disponíveis. Sem essa fonte, o app consulta NVIDIA SMI do sistema e, em Radeon, a biblioteca ADLX do driver. Um traço significa dado indisponível. Fontes diferentes podem medir memória ou potência de formas diferentes.

#### Otimizações avançadas de GPU

Abra **Otimização do PC → GPU → Otimizações avançadas de GPU**. **Diagnosticar memória e GPUs** faz uma leitura pontual. Atualize a leitura se trocar de carga. O painel usa [DXGI](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_6/ns-dxgi1_6-dxgi_adapter_desc3) e consulta [UMA no Direct3D 12](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_feature_data_architecture) quando disponível.

- Em GPUs UMA, a CPU e a GPU compartilham a memória física. O limite de memória compartilhada não indica quanto o jogo usa. Confira os canais de RAM no utilitário do fabricante. O app não deduz canais pelo número de módulos nem altera a reserva da BIOS. Consulte as notas da Intel sobre [memória compartilhada](https://www.intel.com/content/www/us/en/support/articles/000020962/graphics.html) e [Tiger Lake](https://www.intel.com/content/www/us/en/support/articles/000059744/graphics.html).
- Em **AMD • Perfil 3D nativo**, leia a Radeon e confira o adaptador. **Selecionar filtros ativos** propõe desativar MLAA e a filtragem anisotrópica forçada quando ativas. O controle anisotrópico da ADLX é específico de DX9. A imagem pode perder detalhes. Anti-Lag é opcional para latência. Radeon Boost reduz a resolução em movimento em jogos compatíveis e mantém o nível mínimo configurado. O app bloqueia ambos se não confirmar Chill inativo e bloqueia Boost se não descartar conflito com Radeon Super Resolution. Enhanced Sync e os limitadores Chill e FRTC são somente leitura. Veja as [dependências da ADLX](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX/blob/main/SDK/Include/I3DSettings.h).
- O novo painel AMD requer ADLX e identificação do dispositivo e do driver via IADLXGPU3. O backup em `HKLM\SOFTWARE\TR Tweaks\AMD\ADLX3D` é separado dos ajustes experimentais de Registro da Radeon. Restaure antes de usar outro editor de perfil. Os painéis nativos da Intel e da AMD atuam no perfil global do adaptador. Feche os jogos antes de aplicar ou restaurar.
- Na Intel, **Reduzir carga de filtros** prioriza desempenho na filtragem, devolve filtros forçados ao jogo e desliga CMAA e nitidez do driver quando aplicável. A tesselação fica a critério do usuário. Os níveis de nitidez e tesselação seguem a escala do driver. Só é possível alternar o estado mantendo o nível atual ou ativar o nível padrão válido.
- Na NVIDIA, selecione um aplicativo para reduzir os filtros forçados. Essa seleção não altera o perfil base. Na Intel e na NVIDIA, os novos limites de FPS são opcionais. Compare um limitador por vez e verifique [Reflex e sincronização](https://www.nvidia.com/en-us/geforce/guides/system-latency-optimization-guide/). O aviso de espaço abaixo de 10 GiB no volume do perfil é preventivo.
- Os botões de recomendação substituem apenas a seleção pendente. Revise e escolha **Salvar backup e aplicar**. Confirme os valores. Use **Restaurar perfil original** antes de atualizar o driver. Em caso de conflito, releia o adaptador e confira os ajustes no driver. Para medir o efeito, repita a mesma cena e compare FPS, 1% low e p99.

#### Perfis de otimização

Os botões **Desempenho**, **Equilibrado** e **Qualidade** substituem a seleção pendente no painel da fabricante. **Limpar seleção** descarta as escolhas pendentes. Confira os valores antes de salvar o backup e aplicar. Para trocar de perfil após aplicar, restaure primeiro o backup original.

| GPU | Desempenho | Equilibrado | Qualidade |
|---|---|---|---|
| NVIDIA | Filtragem de alto desempenho e otimizações anisotrópicas | Filtragem de qualidade com otimizações desligadas | Alta qualidade e bloqueio de LOD negativo |
| Intel | Filtragem de desempenho e ritmo competitivo | Filtragem equilibrada e ritmo sem suavização | Filtragem de qualidade, anisotrópico 16× e suavização máxima do ritmo |
| AMD | Cache de shaders e otimização de texturas | Apenas cache de shaders | Cache de shaders e tesselação 32 |

Na NVIDIA, os três perfis também selecionam o cache de shaders. NVIDIA e Intel pulam valores incompatíveis ou já aplicados. Os ajustes AMD são experimentais e o driver pode ignorá-los. Os perfis não alteram clocks, potência ou ventoinhas. O resultado varia conforme o jogo.

#### Tweaks NVIDIA • Perfis 3D

Em **Otimização do PC → GPU → Tweaks NVIDIA • Perfis 3D**, selecione o perfil e clique em **Ler perfil**. O TR Tweaks usa a [NVAPI DRS](https://docs.nvidia.com/nvapi/group__drsapi.html) do driver, sem depender do NVIDIA Profile Inspector. O escopo é o perfil do driver. Em máquinas com várias GPUs NVIDIA, a escolha não isola uma placa física.

- **Global • Base Profile** afeta os aplicativos que herdam esses valores. Para limitar a mudança, selecione um dos perfis existentes de Counter-Strike 2, Fortnite, Rocket League, Valorant ou Valve Steam WebHelper. O app não cria perfis nem associa executáveis.
- Consulte o valor atual e escolha apenas o que deseja mudar. **Manter** preserva o ajuste. O catálogo inclui filtragem de texturas, otimizações anisotrópicas, LOD, antisserrilhado, cache de shaders, energia, opções de OpenGL, sincronização vertical, limite de FPS e, por aplicativo, permissão do Ansel. A disponibilidade varia com o driver. O ajuste de LOD exibe o número bruto do driver.
- Compare o resultado no mesmo jogo e cenário. A filtragem pode reduzir a qualidade de imagem, o desempenho máximo pode elevar o consumo e o cache ilimitado pode ocupar mais espaço em disco. Consulte as [opções 3D da NVIDIA](https://www.nvidia.com/content/Control-Panel-Help/vLatest/en-us/mergedProjects/nv3d/Manage_3D_Settings_%28reference%29.htm).
- Feche o jogo e outros editores de perfis. Clique em **Salvar backup e aplicar**, confira o perfil e as mudanças no pedido de confirmação e autorize se estiver de acordo. O aplicativo testa a aplicação e a reversão em memória, salva o backup antes da gravação e relê o perfil depois. Reabra o aplicativo ou jogo.
- Use **Restaurar perfil original** antes de atualizar o driver ou aplicar outra seleção no mesmo perfil. O backup em `HKLM\SOFTWARE\TR Tweaks\NVIDIA\DRS` guarda apenas as entradas modificadas pelo TR Tweaks e é separado por perfil e versão do driver. Valores personalizados voltam ao valor anterior. Ajustes herdados voltam a seguir o perfil pai. Em caso de divergência externa, o processo para e o backup é mantido. Não há restauração de valores alterados antes do primeiro backup.

O catálogo usa uma lista fixa de valores DWORD do [SDK NVIDIA](https://github.com/NVIDIA/nvapi/blob/main/NvApiDriverSettings.h). Não há importação automática de arquivos de terceiros nem ajuste de clocks.

#### Tweaks Intel • Perfil 3D

Em **Otimização do PC → GPU → Tweaks Intel • Perfil 3D**, clique em **Ler GPUs Intel**. Escolha a GPU integrada ou dedicada pelo nome e endereço PCI. O perfil é global para o adaptador escolhido e pode afetar vários aplicativos. A leitura não altera configurações.

- O painel usa a [Intel Graphics Control Library](https://intel.github.io/drivers.gpu.control-library/Control/api.html) fornecida pelo [driver gráfico Intel](https://github.com/intel/drivers.gpu.control-library). Requer identificação PCI, versão do driver e opções 3D legíveis. A lista varia por modelo e driver. Se nenhuma GPU for elegível, o app não oferece a aplicação.
- Há até nove ajustes, incluindo nitidez e tesselação adaptativa. Filtragem de texturas, filtro anisotrópico, CMAA e MSAA podem alterar a qualidade e o custo de renderização. Ritmo de quadros, baixa latência e limite de FPS podem afetar a fluidez, a resposta aos comandos e o consumo. O resultado varia por jogo. Teste uma mudança por vez no mesmo cenário.
- Feche jogos e editores de perfis. Deixe as demais opções em **Manter**. Se houver conflito, desfaça a seleção em conflito e releia a GPU. Clique em **Salvar backup e aplicar** e confira a GPU e os valores antes de confirmar. O app grava os originais em `HKLM\SOFTWARE\TR Tweaks\Intel\3D` antes da primeira alteração e confere o resultado em nova sessão.
- Use **Restaurar perfil original** antes de atualizar o driver, mover a placa de slot ou aplicar outro conjunto de ajustes. O backup cobre apenas os valores alterados pelo app, inclusive o estado do limitador de FPS. Cada GPU e versão do driver tem seu próprio backup. Se uma gravação falhar, o app tenta desfazer as mudanças. Se outro programa alterar um dos valores para uma terceira opção, o app interrompe a restauração e mantém o backup. Confira os valores no driver e releia a GPU antes de tentar de novo.

Na prévia 2.6.13, as gravações Intel foram testadas com adaptadores simulados. A validação em GPUs Intel físicas continua pendente.

#### Tweaks AMD Radeon no Registro

Em **Otimização do PC → GPU → Tweaks AMD Radeon • Registro**, clique em **Detectar placas AMD**. Confira o modelo e a versão do driver. Em máquinas com mais de uma Radeon, selecione a placa pelo identificador exibido. O aplicativo usa a [chave de driver da placa presente](https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdiopendevregkey) e exige um driver AMD. As opções começam desmarcadas.

- Em **Gráficos**, escolha filtragem, tesselação, otimização de texturas, cache de shaders ou Main3D (1, 2 ou 3). Esses ajustes exigem a subchave UMD existente.
- Em **Memória e energia**, escolha o limiar MCLK (1000 a 7000 em passos de 1000 ou 30000), cópia DMA, gravação em blocos, StutterMode, ULPS, suspensão do núcleo ou economia de energia do DRM DMA.
- **Manter** preserva o valor atual. Os números de MCLK e Main3D são parâmetros experimentais. A latência do monitor e a quantidade de núcleos da CPU não determinam a escolha. Confira também as [opções gráficas do AMD Software](https://www.amd.com/en/resources/support-articles/faqs/DH3-012.html).

Feche os jogos e outros controladores. Teste uma mudança por vez. **Salvar backup e aplicar** requer autorização do Windows e confirmação. As mudanças persistem para todas as contas. Reinicie após aplicar ou restaurar. A verificação confirma a gravação no Registro. O efeito depende do driver e pode envolver perda de qualidade, aumento de consumo ou instabilidade.

Antes de trocar os ajustes ou atualizar o driver, use **Restaurar valores originais**. O backup em `HKLM\SOFTWARE\TR Tweaks\Radeon` é específico da placa e versão do driver. A restauração recupera os dados originais, remove os valores criados pelo app e preserva alterações externas divergentes. Se a subchave UMD ficar inacessível, a restauração ainda recupera os ajustes de energia disponíveis. Em caso de conflito ou recuperação parcial, o app mantém o backup para outra tentativa. A proteção térmica permanece intacta.

#### Perfis de eficiência e início do Windows

O overclock automático do núcleo e da VRAM e o modo combinado continuam desativados desde a 2.6.8. O app preserva perfis combinados antigos, mas não os aplica. Você pode excluí-los ou desmarcar uma inicialização antiga. Se a entrada do Windows ainda apontar para uma versão portátil anterior, desmarque a opção antes de trocar de executável. Salvar um novo perfil de eficiência substitui o perfil anterior da mesma placa.

1. Em **Otimização do PC → GPU**, execute **Eficiência automática**. Aguarde a confirmação da melhor etapa. Enquanto o perfil estiver ativo, clique em **Salvar melhor perfil**. Cada placa tem um perfil. Salvar de novo substitui o anterior.
2. Para iniciar o TR Tweaks ao entrar na sua conta, marque **Reaplicar ao entrar no Windows** no perfil desejado. A opção vem desativada. Na versão portátil, deixe o executável em uma pasta local fixa. Se mudar o arquivo de lugar, desmarque e marque a opção novamente no novo local.
3. Ao entrar no Windows, o TR Tweaks mostra os ajustes acima dos gráficos. Ele pede autorização depois de pelo menos 15 segundos de espera e 90 segundos de atividade do Windows. Use **Pular nesta entrada** para cancelar a fila sem desligar a opção. Para prosseguir, autorize a operação pelo UAC e confirme a medição. O app verifica a identidade da GPU, a versão do driver, a faixa de potência e os controles necessários. Mede a referência e testa os passos até a etapa salva. Só mantém essa etapa se o ganho for confirmado novamente. Em computadores com várias GPUs, os testes ocorrem em sequência.
4. Use **Parar e restaurar** para encerrar a sessão. Desmarque a opção para desativar o início automático ou use **Excluir perfil** para remover o perfil depois da sessão. Se uma tentativa for interrompida ou falhar, a reaplicação fica suspensa. Use **Revalidar e aplicar** para tentar novamente. Após troca de driver, execute uma nova varredura e salve o novo resultado.

Antes de entrar no Windows, verifique se outro controlador de GPU, como o MSI Afterburner, está configurado para iniciar junto com o sistema. Se os dois estiverem abertos, o TR Tweaks suspende a tentativa. Feche o outro controlador antes de revalidar o perfil.

Os perfis ficam em `%LOCALAPPDATA%\TR Tweaks\gpu-profiles.json`. O app grava a etapa confirmada e os limites para comparação. O processo elevado calcula os ajustes a partir do driver. A opção registra a entrada **TR Tweaks GPU** na inicialização da conta atual. A autorização do Windows continua obrigatória. O programa precisa permanecer aberto para monitorar a sessão.

O diagnóstico da última fila de inicialização fica em `%LOCALAPPDATA%\TR Tweaks\gpu-login.json`. Ele contém versão, horário, tempo desde a inicialização do sistema e etapas da reaplicação. Quando o executável pode ser lido, a entrada `queued` registra seu SHA-256 em `image_sha256` para distinguir compilações da mesma versão. Em placas NVIDIA compatíveis inclui os offsets, os limites de potência, a temperatura e os alvos das ventoinhas lidos do driver. O estado `testing_target` indica que o teste chegou ao ajuste salvo. Só `active` confirma a ativação. A recusa pode ocorrer por desempenho abaixo de 95% da referência, economia inferior a 2% ou ganho de eficiência inferior a 2%. Use **Parar e restaurar** e mantenha o app aberto até a confirmação para registrar `restored`. O registro é local e serve apenas para diagnóstico.

#### Eficiência automática em GPUs NVIDIA, AMD e Intel

Em **Otimização do PC → GPU**, use **Consultar NVIDIA / Intel** ou, na seção **AMD Radeon • ADLX**, **Consultar GPUs compatíveis**. Escolha **Eficiência automática** na placa desejada. Salve o trabalho, feche o MSI Afterburner e restaure o perfil original antes de iniciar.

| Driver | Limite e medição |
|---|---|
| NVIDIA NVML | Limite em watts. Se o SMI não fornecer o consumo, o app usa amostras da NVML quando consegue identificar a placa sem ambiguidade. |
| AMD ADLX | Limite em percentual da potência de fábrica, com consumo em watts informado pela GPU. Requer controle manual de potência e perfil de fábrica. |
| Intel IGCL | Limite sustentado da GPU em watts. O app calcula a potência média pela variação da energia em joules ao longo do tempo. Requer controle absoluto e um limite de fábrica positivo. |

Em GPUs AMD e Intel integradas e dedicadas, a disponibilidade depende do driver. O app exige identificação da GPU correspondente no Direct3D, limites de potência válidos e telemetria de temperatura, uso e consumo. Não usa os limites compartilhados do processador como alternativa. A leitura do limite configurado no driver não prova que o consumo caiu. Por isso o teste mede o consumo separadamente. A validação física em AMD e Intel ainda está pendente nesta prévia.

O teste Direct3D mede a referência e tenta reduções de 5%, 10%, 15% e 20%, respeitando a faixa e os incrementos disponíveis. Descarta dois segundos de aquecimento e usa a mediana de cinco medições por etapa, com pelo menos 50% de uso da GPU. O app compara cálculos verificados por segundo e por watt. O resultado não prevê FPS em jogos.

A melhor opção precisa preservar pelo menos 95% do desempenho, reduzir o consumo em pelo menos 2% e aumentar a eficiência em pelo menos 2% em duas medições. Se não houver ganho confirmado, o app tenta restaurar o limite de fábrica. A medição para aos 72 °C. Com o perfil ativo, o app tenta restaurar aos 78 °C, ao perder a telemetria de segurança, ao parar ou ao fechar. Se outro programa mudar o limite, confira o driver. O modo não grava tensão, frequência nem ajustes de ventoinha.

#### Ajustes experimentais por sessão

Use **Consultar NVIDIA / Intel** ou, na seção AMD, **Consultar GPUs compatíveis**. Confira o modelo e escolha um ajuste por vez. Os botões indicam os limites da tentativa. Uma consulta bem-sucedida não garante que o driver aceitará a gravação. Autorize o Windows e confirme os riscos. Use **Parar e restaurar** para encerrar e aguarde a verificação.

| Driver | Undervolt | Ventoinha |
| --- | --- | --- |
| NVIDIA NVML | Indisponível pela interface usada | Perfil crescente por temperatura |
| AMD ADLX | Modo automático se o driver oferecer | Elevação do mínimo em cerca de 10% da faixa, respeitando os passos do driver |
| Intel IGCL | Limite de tensão em passos negativos de 5 mV até −20 mV, somente se a faixa permitir | Perfil crescente por temperatura |

- **Ventoinhas NVIDIA e Intel** · Requerem controle automático inicial. O app solicita pelo menos 75%, sobe para 85% a 60 °C e 100% a 68 °C, sem reduzir o alvo durante a sessão. O pedido ao driver não comprova rotação física. A parada tenta restaurar o modo automático de cada canal. Na AMD, o app preserva a curva do driver e altera apenas o mínimo quando suportado.
- **Ajustes individuais AMD** · Os modos automáticos exigem perfil de fábrica. O ADLX controla a varredura. A parada aguarda o retorno do driver antes de tentar restaurar. Se a operação ultrapassar cinco minutos, confira o estado no AMD Software. **Restaurar padrão AMD** não recupera perfis personalizados.
- **Proteções** · Feche outros controladores e restaure os perfis originais antes de iniciar. O processo de ajuste monitora a temperatura da GPU mesmo com o gráfico pausado. A 78 °C, na perda de telemetria, ao parar ou fechar o app, tenta restaurar o estado original. A temperatura da GPU não mede necessariamente a temperatura da memória. Falhas de energia, travamentos e alterações externas podem impedir a restauração. Confira os valores no driver antes de repetir. A reaplicação ao entrar no Windows exige adesão por GPU e nova validação.

- **Antes de ajustar** · Salve o trabalho e exporte o perfil atual na ferramenta do fabricante. Evite ferramentas simultâneas de ajuste, inclusive perfis automáticos na inicialização. Ajustes fora da especificação podem causar instabilidade, perda de dados e afetar a garantia. Em caso de falha, confira os valores no software do fabricante antes de repetir. Veja as [orientações da AMD](https://www.amd.com/en/resources/support-articles/faqs/DH3-020.html).

### Políticas do computador e PowerShell

Em **Ajustes → Computador**, há opções individuais para bloquear gravação de jogos, ocultar Widgets no Windows 11 e restringir resultados em nuvem no Windows Search. Elas afetam todas as contas e podem depender da edição do Windows. Reative pelo botão **Restaurar** da mesma política. As políticas externas são preservadas. Fontes da Microsoft para [Game DVR](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-applicationmanagement#allowgamedvr), [Widgets](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-newsandinterests#allownewsandinterests) e [Cloud Search](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-search#allowcloudsearch).

Em **Manutenção → PowerShell**, escolha uma operação e confirme na tela. [Optimize-Volume](https://learn.microsoft.com/en-us/powershell/module/storage/optimize-volume) permite analisar o volume do Windows e, separadamente, reenviar TRIM em SSD local, saudável e identificado sem ambiguidade. Não use ReTrim como rotina de desempenho em jogos. A [limpeza do cache de Otimização de Entrega](https://learn.microsoft.com/en-us/powershell/module/deliveryoptimization/delete-deliveryoptimizationcache) preserva arquivos fixados e pode exigir novos downloads. É permanente. Nenhuma ação é executada ao abrir a tela.


Acesse **Otimização do PC** logo abaixo de Início no menu lateral. O painel atualiza o uso de CPU, RAM física e espaço ocupado nos discos a cada segundo enquanto está aberto. A primeira leitura de CPU precisa de duas amostras. O uso de disco indica capacidade ocupada, não velocidade de leitura ou escrita.

### Monitor flutuante e jogos

Em **Visão geral → Ao vivo**, ligue o **Monitor flutuante** e arraste a logo para reposicionar a janela. Ela exibe CPU, memória física e a leitura mais alta de um motor 3D por processo, a cada segundo. Um traço indica que a leitura está indisponível. A janela pode ficar oculta em tela cheia exclusiva. Feche pelo × para encerrar a coleta.

Abra **Revisar configurações de jogos** para conferir as preferências de Modo de Jogo, captura e aceleração do mouse. **Padrão** indica ausência de valor explícito. **Revisar** abre o ajuste correspondente. Use **Atualizar** depois de mudar alguma opção fora do app.

Em **Procurar jogos abertos**, o TR Tweaks lista janelas desta sessão com executáveis reconhecidos pelo Windows ou localizados na pasta de jogos Steam. Confira o caminho antes de confirmar. Somente um processo com prioridade normal pode passar para **Acima do normal**. Isso pode prejudicar o áudio ou outros programas. Use **Comparar** para medir o efeito na mesma tarefa.

Use **Restaurar prioridade** ou saia normalmente pela bandeja. Minimizar mantém a sessão ativa. Se o TR Tweaks encerrar de forma inesperada, reiniciar o jogo desfaz a alteração. A prioridade de um processo que mudou para outra classe é preservada.

### Medições por hardware

Abra **Otimização do PC → Visão geral**. As leituras ficam na sessão e não são enviadas ao GitHub.

| Área | O que conferir |
| --- | --- |
| Ao vivo | CPU, uso da RAM, memória comprometida e limite do Windows. O alerta de 90% sugere investigar os aplicativos e a paginação. |
| Hardware | CPU, módulos de memória, GPU, driver, HAGS, tela principal e espaço livre. Use **Atualizar leituras** para renovar os dados de sensores e modos de vídeo. |
| Comparar | Inicie **A**, execute uma tarefa durante 30 segundos e mude um único ajuste. Inicie **B** repetindo a tarefa. Uma nova coleta A concluída substitui a comparação anterior. |
| Mouse | Mova o mouse dentro da janela por 10 segundos. Repita o mesmo movimento com outra configuração. A taxa mede eventos recebidos pelo app e pode diferir da frequência USB. |
| Quadros | Arraste ou cole o caminho de uma captura CSV do PresentMon e importe como A. Repita com outra captura do mesmo jogo em B. |

**Comparar** usa duas leituras de CPU e uma amostra de memória por segundo. Os aplicativos acessíveis nas duas pontas são agrupados pelo nome do executável. A memória privada por aplicativo é a do fim de cada coleta. O total de memória privada não equivale ao consumo de RAM física. O aplicativo continua a medição se for minimizado. Encerrar o processo descarta os resultados não salvos.

**Quadros** lê CSV local UTF-8 de até 32 MiB com separador vírgula, ponto decimal, pelo menos 100 intervalos positivos, coluna `Application` e uma coluna de intervalo. Quando o CSV inclui dois relógios, o leitor usa `MsBetweenPresents` em todo o arquivo. Na ausência dessa coluna, usa `FrameTime` ou `MsBetweenAppStart`. Use um processo e uma cadeia de apresentação por arquivo. Campos com vírgulas internas não são suportados. O FPS médio corresponde a 1000 dividido pelo intervalo médio em ms. O 1% low usa a média dos intervalos do 1% mais lento, arredondado para cima. O p99 é o percentil 99 por posto. Repita a mesma cena, duração e resolução para comparar. O TR Tweaks não captura a tela nem instala o PresentMon.

As temperaturas são instantâneas e dependem do provedor do LibreHardwareMonitor ou do utilitário NVIDIA instalado no diretório do sistema. A indicação de HAGS consulta o driver da tela principal. A capacidade BAR1 sozinha não confirma Resizable BAR. Verifique o estado no painel do fabricante e teste Reflex dentro de cada jogo. Nenhuma dessas verificações altera o firmware ou instala drivers.

### Ações do Windows

O **Gerenciador de inicialização** funciona dentro do TR Tweaks. Os atalhos para o Gerenciador de Tarefas e o painel de energia continuam disponíveis.

- **Inicialização** reúne em uma lista as entradas Run, as pastas de inicialização e os aplicativos empacotados. Busque pelo nome ou caminho. As entradas compatíveis permitem ativar e desativar após confirmação. Itens sem permissão ou sem suporte aparecem para consulta.
- **Saúde do SSD** aparece apenas na tela da unidade selecionada. O Windows informa o estado e, quando disponíveis, temperatura e desgaste consumido. Não há estimativa de vida útil.



### Ajustes

O grupo **Interface** permite abrir submenus sem atraso configurado (0 ms) e arrastar janelas pelo contorno. Os ajustes foram inspirados no [Winutil](https://github.com/ChrisTitusTech/winutil/blob/main/config/tweaks.json). Se você aplicou 200 ms pelo TR Tweaks, restaure esse ajuste antes de aplicar 0 ms. O grupo **Jogos** permite ocultar o painel inicial da Game Bar. O grupo **Privacidade** permite desativar a personalização com dados de diagnóstico.

Em **Minha conta**, pesquise por nome, grupo ou valor do Registro. Marque os ajustes diretamente na lista. **Selecionar tudo** e **Restaurar tudo** respeitam a pesquisa. Marcações ocultas também aparecem na revisão. **Desmarcar** limpa a seleção.

Tema escuro dos aplicativos e do Windows, barras de rolagem sempre visíveis, encaixe de janelas e exibição de arquivos ocultos são escolhas individuais em **Ajustes → Minha conta**. A seleção em lote ignora essas opções. Os três atalhos de acessibilidade, a visualização geral de pastas e a otimização de jogos em janela exigem seleção manual. O TR Tweaks preserva os demais parâmetros de acessibilidade e as preferências de HDR e VRR. A alteração de jogos em janela exige Windows 11. Confira os valores antes de confirmar. Pode ser necessário um novo login.

Em **Computador**, cada alteração exige administrador e confirmação individual. Políticas existentes são protegidas. É possível limitar as transferências de atualizações entre PCs, os apps da Store em segundo plano e o compartilhamento de atividades ou da área de transferência. Restringir apps em segundo plano pode interromper notificações e sincronização. O botão **Restaurar** remove a política criada pelo TR Tweaks se ela ainda corresponder ao valor gravado. A edição do Windows pode limitar os efeitos.

Para desfazer ajustes de conta, marque os itens com backup ou use Restaurar tudo na mesma aba. O backup é individual. Se o lote parar, revise os itens verificados e pendentes na próxima abertura. Confirme a revisão e restaure ou reaplique apenas os itens necessários. Se o valor atual divergir do esperado, a aplicação bloqueia a restauração desse item. Os backups em %LOCALAPPDATA%\TR Tweaks precisam ser preservados até a restauração.

#### Proteções do Windows

Em **Otimização do PC → Ajustes → Computador → Segurança avançada**, as opções de segurança exigem administrador, reconhecimento do risco e confirmação individual. A seleção em lote não inclui essas opções. Mantenha as proteções em computadores compartilhados e de trabalho. O impacto das mitigações varia conforme a geração do processador, a versão do Windows e a carga de trabalho. A [análise da Microsoft](https://www.microsoft.com/en-us/security/blog/2018/01/09/understanding-the-performance-impact-of-spectre-and-meltdown-mitigations-on-windows-systems/) descreve diferenças entre PCs e servidores com uso intenso de entrada e saída.

- **VBS** mostra o [estado informado pelo Windows](https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity). Quando está habilitado, o TR Tweaks permite solicitar a desativação por política local. Isso pode afetar o isolamento de credenciais e a integridade da memória. O app respeita políticas existentes e bloqueios do firmware.
- **Mitigações de CPU** usa a configuração documentada pela Microsoft para [Spectre v2 e Meltdown](https://support.microsoft.com/help/4073119). A desativação reduz a proteção contra exposição de dados e pode afetar outras mitigações. O cartão indica a configuração gravada. O estado efetivo depende do Windows, do processador e do microcódigo.

Reinicie manualmente para aplicar ou restaurar. A opção **Restaurar** remove apenas as configurações criadas pelo TR Tweaks que continuam com os valores esperados. Não substitui políticas externas. O aplicativo não executa o script de referência.

### Internet

As abas Conexão e DNS permanecem acessíveis durante a rolagem. Em DNS, os controles de adaptador, protocolo, filtro e teste ficam acima da lista de provedores.

Em **Otimização do PC → Internet → Conexão**, clique em **Analisar conexão**. A tela mostra o link local e os contadores de erros RX/TX dos adaptadores ativos. Esses números não medem o desempenho da operadora.

A revisão compara a janela automática TCP do perfil Internet com `Normal`, e RSS e Task Offload com `Enabled`. O ganho depende da rede, da placa e do driver. Após confirmação, o app salva os valores anteriores e aplica as diferenças com privilégios de administrador. As alterações podem afetar todos os adaptadores e interromper conexões. Para desfazer, analise novamente e selecione **Restaurar conexão**. Se houver falha parcial, repita a análise para acessar a restauração.

#### DNS

Em **Otimização do PC → Internet → DNS**, escolha a conexão e IPv4 ou IPv6. Por padrão aparecem os pares IPv4 e IPv6 da [Cloudflare](https://developers.cloudflare.com/1.1.1.1/ip-addresses/) e do [Google](https://developers.google.com/speed/public-dns/docs/using), conferidos na documentação em 27/12/2026. **Testar DoH** consulta example.com por HTTPS pela rota padrão, separadamente do ranking, sem alterar o DNS do Windows. Para os outros perfis, marque **Mostrar catálogo antigo**. O catálogo foi extraído das seis listas do arquivo DnsJumper.ini fornecido para o projeto (DNS Jumper 2.3, 2023). Ele contém 75 perfis e 146 endereços distintos. Os nomes e os grupos refletem o arquivo original. Verifique se o provedor escolhido ainda opera os endereços e oferece a filtragem esperada.

- Autorize os testes UDP sem criptografia. Use **Testar visíveis** para comparar os perfis filtrados com três tentativas por IP. O teste consulta example.com pelo adaptador selecionado. VPNs e redes corporativas podem bloquear ou redirecionar consultas. Até 16 IPs são medidos em paralelo, com espera de até 800 ms por resposta e pelo menos 150 ms entre envios ao mesmo IP durante a rodada.
- A lista prioriza a taxa de resposta do endereço menos confiável de cada perfil e desempata pela mediana do primário. O destaque indica o melhor resultado visível com pelo menos 90% de respostas por endereço. Uma comparação curta não comprova a segurança nem a estabilidade do provedor.
- Use **Validar** no perfil escolhido para medir dez vezes cada IP. Para validar todos os perfis filtrados, marque **Completo** e use **Testar visíveis**. Cancelar descarta os resultados. **Aplicar** exige pelo menos nove respostas válidas em dez por endereço, revisão e confirmação. A troca requer permissões do Windows e pode interromper o acesso à rede. Para voltar, selecione o mesmo adaptador e protocolo e use **Restaurar**. O backup fica em `%LOCALAPPDATA%\TR Tweaks`. O TR Tweaks não sobrescreve um valor divergente alterado fora do aplicativo.

O painel usa as APIs de configuração de DNS do Windows 10 build 19041 ou posterior. O catálogo é embutido. O executável do DNS Jumper não é necessário.

### Dynamic Boost Performance

Abra **Otimização do PC → Energia** para ativar o **Dynamic Boost Performance - Max**. Na primeira abertura desta versão, o TR Tweaks também oferece a ativação se o perfil precisar ser instalado ou atualizado. O plano só muda após confirmação.

1. **Instalar e ativar** cria uma cópia do plano atual, preservando as configurações de tela, disco e botões. O app confere os parâmetros antes de reutilizar um plano existente. Se houver mais de um plano compatível e a escolha for ambígua, ele interrompe a operação.
2. **Desempenho máximo** define os estados mínimo e máximo da CPU em 100% e solicita que todos os núcleos permaneçam disponíveis na tomada e na bateria. Em dispositivos compatíveis, também solicita boost agressivo, prioridade de desempenho e remove o teto de frequência do plano. A frequência real varia com o hardware, a temperatura e a carga.
3. **Verifique os contadores** de processadores lógicos disponíveis e estacionados. A tela consulta o Windows a cada segundo. Um processador disponível pode estar ocioso. O [CPMinCores em 100%](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-core-parking-cpmincores) desativa o estacionamento pelo algoritmo de energia. Se o limite global estiver em zero, o app mostra a correção antes de aplicá-la. Pode ser necessário abrir como administrador.
4. **Restaurar anterior** reativa o plano salvo e mantém a cópia instalada. Se o app corrigiu o limite global, também restaura o valor anterior. Preserve a pasta de backups.

O uso de energia, a temperatura e o ruído podem aumentar. Em notebooks, a bateria pode durar menos. As proteções térmicas e os ajustes de segurança do Windows permanecem independentes do plano.

### Manutenção

**Criar ponto de restauração** exige privilégios de administrador e Proteção do Sistema ativa. O app consulta o Windows para confirmar o identificador do novo ponto. Se o Windows limitar a frequência de criação, o TR Tweaks mantém esse limite. A restauração é feita pelo próprio Windows.

**Consultar integridade da imagem** consulta o estado conhecido pelo DISM. **Verificar arquivos sem reparar** executa o SFC em modo de verificação. As duas ações são independentes dos reparos.

Antes de limpar versões substituídas, analise o espaço dos componentes. A limpeza usa DISM sem `/ResetBase` e não pode ser desfeita pelo TR Tweaks. O app pede confirmação separada para limpar o cache DNS e para cada reparo. DISM pode baixar componentes. SFC e DISM exigem administrador, podem demorar e não têm restauração pelo aplicativo. Aguarde até o final.

Veja a [comparação com o painel de referência](COBERTURA.md) para conhecer os limites de cada área.

## Menu lateral

Use **Ctrl+K** para buscar uma seção ou uma unidade e **Enter** para abrir o primeiro resultado. Em **Ajustes**, proteja caminhos, altere o idioma ou reduza as animações. Salve os ajustes antes de sair.

Ao iniciar com `--tray`, o TR Tweaks usa o menu nativo do Windows e só carrega a interface gráfica e inicia a varredura da tela inicial ao abrir a janela. Após a primeira abertura, minimizar mantém a interface carregada para preservar o estado da sessão. Os atalhos da bandeja podem iniciar diretamente a análise escolhida. Minimizar durante uma varredura permite que ela termine.

Minimize para a bandeja. Clique com o botão esquerdo para o menu compacto e com o direito para todos os atalhos. **Sair do TR Tweaks** encerra o monitor.

## Dados locais e atualizações

Preferências e dados de reversão ficam em `%LOCALAPPDATA%\TR Tweaks` e podem incluir caminhos locais. Não há telemetria. A análise funciona offline. Os testes opcionais de DNS, as atualizações e alguns reparos do Windows podem acessar a rede.

### Atualização manual

O pacote portátil 2.7.3 não faz consultas automáticas de atualização do próprio aplicativo. Para atualizar, confira os arquivos na [página de versões](https://github.com/Thiago-Roqu3/TR-Tweaks/releases) e siga as instruções da nova versão.

## Compilação no Windows

Instale Rust estável MSVC x64, Visual Studio Build Tools com C++ e o Windows SDK. O Cargo usa a pasta target por padrão. Para poupar espaço na unidade do sistema, defina CARGO_TARGET_DIR em outra unidade.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Para gerar o executável de distribuição, use `./build-release.ps1` no PowerShell com a política de execução permitida pelo administrador. O script verifica as proteções do PE e a substituição de caminhos locais. Use `./package-release.ps1 -Portable` em uma árvore limpa para gerar o executável portátil, o manifesto e o ZIP opcional com a documentação. O pacote de teste do CI é separado. Consulte SECURITY.md para assinatura e publicação.

Para incluir as verificações locais de discos e rede, execute `cargo test --release --locked -- --include-ignored`. Os testes de exclusão usam arquivos temporários próprios. O fluxo do GitHub Actions gera um artefato para revisão sem publicar releases. Veja as [instruções para contribuir e auditar as dependências](CONTRIBUTING.md).
