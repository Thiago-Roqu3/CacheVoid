<div align="center">
  <img src="images/TR.png" width="104" alt="Logo do TR Tweaks">
  <h1>TR Tweaks</h1>
  <p>Limpeza de caches, inicialização e ajustes do Windows em um aplicativo com instalação automática.</p>
  <p>
    <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/Thiago-Roqu3/TR-Tweaks?style=flat-square&color=63e1f3&label=vers%C3%A3o"></a>
    <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/actions/workflows/windows.yml"><img alt="Testes no Windows" src="https://github.com/Thiago-Roqu3/TR-Tweaks/actions/workflows/windows.yml/badge.svg"></a>
    <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-6479f4?style=flat-square">
    <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-bb9aff?style=flat-square">
  </p>
  <p><strong><a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest/download/TRTweaks.exe">Baixar TRTweaks.exe</a></strong> · <a href="https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest">Versões e checksums</a> · <a href="SECURITY.md">Segurança</a> · <a href="CONTRIBUTING.md">Contribuir</a></p>
</div>

O TR Tweaks analisa os discos locais, estima quanto espaço os caches ocupam e mostra os arquivos selecionados antes da exclusão. Feito em Rust para Windows x64, é instalado no perfil do usuário e permite limpar arquivos offline.

**Novidades da [versão 2.6.8](CHANGELOG.md)** · [Central de atualizações](#central-de-atualizações) · [Comparar desempenho](#medições-por-hardware). [Como atualizar](#como-atualizar) · [Primeira limpeza](#primeira-limpeza) · [Otimização do PC](#otimização-do-pc) · [Dados e atualizações](#dados-locais-e-atualizações)

## Como atualizar

**Pacote de teste (preview)** · Execute sem elevação. A prévia é portátil, sem assinatura, instalação ou atualização automática. Ela usa o mesmo perfil de configurações do TR Tweaks. As instruções de instalação abaixo se aplicam à distribuição oficial assinada.

**Primeira migração para TR Tweaks** · Feche o aplicativo anterior pela bandeja e abra [TRTweaks.exe](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest/download/TRTweaks.exe) uma vez. O nome do arquivo e o endereço do repositório mudaram. O instalador registra o novo atalho e a desinstalação no Painel de Controle, preservando a cópia anterior como backup.

O perfil fica em `%LOCALAPPDATA%\TR Tweaks`. Na primeira abertura, o aplicativo move o perfil antigo inteiro se o destino ainda não existir. Caso as duas pastas existam, ele usa a nova e preserva a anterior separadamente. Não apague os backups enquanto precisar reverter ajustes.

**Atualizações seguintes** · Ao abrir sem elevação, o aplicativo verifica o GitHub, confere os arquivos e instala novas versões automaticamente. A versão instalada entra em uso na próxima abertura. O parâmetro `--tray` continua disponível.

**Atualizando da v1?** [Veja o que mudou na v2.0.0](CHANGELOG.md) e confira a orientação sobre preferências de GPU antes de atualizar. Para diminuir o movimento da interface, abra **Ajustes → Reduzir animações → Salvar ajustes**.

## Como começar

Abra o executável para instalar o TR Tweaks automaticamente no seu perfil. O app cria um atalho no menu Iniciar. Para remover, saia pela bandeja e abra **Painel de Controle → Programas e Recursos → TR Tweaks → Desinstalar**. As configurações, os backups e o arquivo baixado são preservados. Use sua conta normal para a limpeza. Os recursos que dependem de administrador são identificados na interface.

Para conferir o download no PowerShell, abra a pasta do arquivo e execute `Get-FileHash .\TRTweaks.exe -Algorithm SHA512`. Compare o resultado com a linha de `TRTweaks.exe` no arquivo `SHA512.txt` da mesma versão. Na distribuição oficial confira também o publicador e o status válido com Get-AuthenticodeSignature .\TRTweaks.exe. Consulte [Segurança](SECURITY.md) antes da primeira instalação.

| Quero… | Onde começar |
|---|---|
| Limpar caches de navegadores e IDEs | **Início** → **Revisar e limpar** |
| Proteger arquivos ou pastas | **Ajustes** → **Exclusões** |
| Consultar a saúde de um SSD | Selecione a letra da unidade na barra lateral |
| Gerenciar programas ao entrar no Windows | **Otimização do PC** → **Inicialização** |
| Ver CPU, memória e energia | **Otimização do PC** |
| Conferir o resultado de uma limpeza | A tela da unidade mostra o resumo e as falhas ao concluir a operação. |

> [!WARNING]
> A exclusão é permanente e não passa pela Lixeira. **Marcar visíveis** exige marcar **Manuais** para incluir itens de revisão manual. Caches identificados como **Shaders · individual** exigem marcação direta. Apagá-los pode causar travadas temporárias durante a recompilação. As seleções de outros filtros continuam marcadas. Confira os caminhos na tela de confirmação.

## Primeira limpeza

1. Abra **TRTweaks.exe**. O painel mostra a unidade em análise. Em **Armazenamento**, selecione a letra para mudar de unidade. Feche os aplicativos que pretende limpar.
2. Abra **Ver itens do disco** ou clique na unidade na barra lateral. A bandeja também oferece atalhos para temporários, navegadores e desenvolvimento.
3. Para uma seleção conservadora, use **Marcar reconhecidos**. **Marcar visíveis** preserva os shaders. A opção **Manuais** vale para uma seleção em lote. A revisão exige confirmação separada para itens ocultos pelo filtro.
4. Clique em **Revisar seleção**. Confira os caminhos, desmarque tudo que deseja manter e confirme a exclusão permanente. Só então pressione **Excluir permanentemente**.

A análise ignora pastas de código chamadas `src`. Uma pasta com cache no nome pode conter trabalho pessoal. O reconhecimento por nome, caminho e processo é uma estimativa. Mantenha backups. A validação pode rejeitar arquivos em uso ou alterados. Pastas parcialmente removidas podem gerar uma falha. A variação de espaço livre também depende de outras gravações no disco.

## Central de atualizações

Abra **Atualizações** no menu lateral. A consulta inicial identifica sistema, placa-mãe, processador, memória, BIOS e dispositivos presentes. **Reler PC** refaz o inventário. A atualização do próprio TR Tweaks continua em **Ajustes**.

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

#### Tweaks AMD Radeon no Registro

Em **Otimização do PC → GPU → Tweaks AMD Radeon • Registro**, clique em **Detectar placas AMD**. Confira o modelo e a versão do driver. Em máquinas com mais de uma Radeon, selecione a placa pelo identificador exibido. O aplicativo usa a [chave de driver da placa presente](https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdiopendevregkey) e exige um driver AMD. As opções começam desmarcadas.

- Em **Gráficos**, escolha filtragem, tesselação, otimização de texturas, cache de shaders ou Main3D (1, 2 ou 3). Esses ajustes exigem a subchave UMD existente.
- Em **Memória e energia**, escolha o limiar MCLK (1000 a 7000 em passos de 1000 ou 30000), cópia DMA, gravação em blocos, StutterMode, ULPS, suspensão do núcleo ou economia de energia do DRM DMA.
- **Manter** preserva o valor atual. Os números de MCLK e Main3D são parâmetros experimentais. A latência do monitor e a quantidade de núcleos da CPU não determinam a escolha. Confira também as [opções gráficas do AMD Software](https://www.amd.com/en/resources/support-articles/faqs/DH3-012.html).

Feche os jogos e outros controladores. Teste uma mudança por vez. **Salvar backup e aplicar** requer autorização do Windows e confirmação. As mudanças persistem para todas as contas. Reinicie após aplicar ou restaurar. A verificação confirma a gravação no Registro. O efeito depende do driver e pode envolver perda de qualidade, aumento de consumo ou instabilidade.

Antes de trocar os ajustes ou atualizar o driver, use **Restaurar valores originais**. O backup em `HKLM\SOFTWARE\TR Tweaks\Radeon` é específico da placa e versão do driver. A restauração recupera os dados originais, remove os valores criados pelo app e preserva alterações externas divergentes. Se a subchave UMD ficar inacessível, a restauração ainda recupera os ajustes de energia disponíveis. Em caso de conflito ou recuperação parcial, o app mantém o backup para outra tentativa. A proteção térmica permanece intacta.

#### Perfis por GPU e início do Windows

1. Em **Otimização do PC → GPU**, execute **Automático combinado** ou **Eficiência automática**. Aguarde a confirmação da melhor etapa. Enquanto o perfil estiver ativo, clique em **Salvar melhor perfil**. Cada placa tem um perfil. Salvar de novo substitui o anterior.
2. Para iniciar o TR Tweaks ao entrar na sua conta, marque **Reaplicar ao entrar no Windows** no perfil desejado. A opção vem desativada. Na versão portátil, deixe o executável em uma pasta local fixa. Se mudar o arquivo de lugar, desmarque e marque a opção novamente no novo local.
3. Ao entrar no Windows, o TR Tweaks mostra os ajustes acima dos gráficos. Ele pede autorização depois de pelo menos 15 segundos de espera e 90 segundos de atividade do Windows. Use **Pular nesta entrada** para cancelar a fila sem desligar a opção. Para prosseguir, autorize a operação pelo UAC e confirme a medição. O app verifica a identidade da GPU, a versão do driver, a faixa de potência e os controles necessários. Mede a referência e testa os passos até a etapa salva. Só mantém essa etapa se o ganho for confirmado novamente. Em computadores com várias GPUs, os testes ocorrem em sequência.
4. Use **Parar e restaurar** para encerrar a sessão. Desmarque a opção para desativar o início automático ou use **Excluir perfil** para remover o perfil depois da sessão. Se uma tentativa for interrompida ou falhar, a reaplicação fica suspensa. Use **Revalidar e aplicar** para tentar novamente. Após troca de driver, execute uma nova varredura e salve o novo resultado.

Antes de entrar no Windows, verifique se outro controlador de GPU, como o MSI Afterburner, está configurado para iniciar junto com o sistema. Se os dois estiverem abertos, o TR Tweaks suspende a tentativa. Feche o outro controlador antes de revalidar o perfil.

Os perfis ficam em `%LOCALAPPDATA%\TR Tweaks\gpu-profiles.json`. O app grava a etapa confirmada e os limites para comparação. O processo elevado calcula os ajustes a partir do driver. A opção registra a entrada **TR Tweaks GPU** na inicialização da conta atual. A autorização do Windows continua obrigatória. O programa precisa permanecer aberto para monitorar a sessão.

O diagnóstico da última fila de inicialização fica em `%LOCALAPPDATA%\TR Tweaks\gpu-login.json`. Ele contém versão, horário, tempo desde a inicialização do sistema e etapas da reaplicação. Quando o executável pode ser lido, a entrada `queued` registra seu SHA-256 em `image_sha256` para distinguir compilações da mesma versão. Em placas NVIDIA compatíveis inclui os offsets, os limites de potência, a temperatura e os alvos das ventoinhas lidos do driver. O estado `testing_target` indica que o teste chegou ao ajuste salvo. Só `active` confirma a ativação. A recusa pode ocorrer por desempenho abaixo de 95% da referência, economia inferior a 2% ou ganho de eficiência inferior a 2%. Use **Parar e restaurar** e mantenha o app aberto até a confirmação para registrar `restored`. O registro é local e serve apenas para diagnóstico.

#### Automático combinado

Em **Otimização do PC → GPU**, consulte as placas e escolha **Automático combinado**. Salve o trabalho, exporte seu perfil e feche outras ferramentas de ajuste. A opção exige que os quatro controles estejam disponíveis na mesma placa, com leitura de volta pelo driver. GPUs integradas com memória compartilhada ficam fora do modo combinado. Os ajustes individuais continuam disponíveis conforme o suporte do driver.

O app mede o perfil original e testa até quatro combinações. A cada etapa, aumenta o núcleo em 15 MHz, sobe um passo de VRAM e reduz o limite de potência da GPU em até 20% no total. Mantém a ventilação sob controle durante os ajustes. A tensão fica inalterada.

| Driver | Núcleo e VRAM | Ventilação |
|---|---|---|
| NVIDIA NVML | Núcleo até +60 MHz e offsets de memória de +14, +30, +44 e +60 MHz | Alvos de 75%, 85% e 100% conforme a temperatura |
| AMD ADLX | Limites máximos de núcleo e VRAM até +60 MHz nas dedicadas com as duas interfaces manuais compatíveis | Aumenta o mínimo e preserva a curva do driver |
| Intel IGCL | Núcleo até +60 MHz e até quatro passos de VRAM de 50 MT/s ou 0,05 GB/s em dedicadas compatíveis | Alvos de 75%, 85% e 100% conforme a temperatura |

Cada rodada mede cálculos Direct3D e confere blocos de 32 MiB de memória. Após dois segundos de aquecimento, exige 13 leituras seguidas com uso de pelo menos 50% e calcula as medianas de desempenho e consumo. O app repete a combinação com melhor desempenho por watt entre as aprovadas. Nas duas medições, exige pelo menos 95% do desempenho original, 2% de economia e 2% de ganho por watt. O teste sintético não garante FPS nem estabilidade em todos os jogos.

A medição para aos 72 °C. Sem ganho confirmado, ao cancelar, ao sair ou aos 78 °C em sessão ativa, o app tenta restaurar os quatro controles, inclusive quando uma restauração falha. Um ajuste externo divergente é preservado. Se houver falha ou travamento, confira o perfil no driver. Na Intel, a VRAM pode ficar pendente até reiniciar. Nesse caso, o app solicita o valor original, interrompe a varredura e recomenda conferir a configuração antes da reinicialização. Validação física em AMD e Intel pendente.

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

| Driver | Núcleo e memória | Undervolt | Ventoinha |
| --- | --- | --- | --- |
| NVIDIA NVML | Núcleo P0 em passos de 15 MHz até +60 MHz. VRAM com offsets NVML de +14, +30, +44 e +60 MHz | Indisponível pela interface usada | Perfil crescente por temperatura |
| AMD ADLX | Modos automáticos do fabricante. VRAM apenas em dedicada | Modo automático se o driver oferecer | Elevação do mínimo em cerca de 10% da faixa, respeitando os passos do driver |
| Intel IGCL | Núcleo até +60 MHz. VRAM dedicada em passos de 50 MT/s ou 0,05 GB/s conforme a unidade do driver, até quatro passos | Limite de tensão em passos negativos de 5 mV até −20 mV, somente se a faixa permitir | Perfil crescente por temperatura |

- **VRAM GeForce** · Os valores exibidos são os offsets solicitados ao driver. Na RTX 4060 testada, +60 MHz de offset NVML equivalem a cerca de +30 MHz no clock de memória informado pelo driver. O app usa valores pares para evitar arredondamento de offsets ímpares.
- **Overclock individual NVIDIA e Intel** · A varredura verifica os cálculos Direct3D em relação à CPU, primeiro no estado original e depois em cada etapa. Exige 12 amostras consecutivas sob carga de pelo menos 50% em até 24 tentativas por etapa. Na NVIDIA também exige P0. O teste de VRAM compara blocos de 32 MiB, sem cobrir toda a memória. Não há garantia de estabilidade. A subida para aos 72 °C.
- **Intel** · A leitura nativa usa DXGI e WDDM. Alguns controladores de memória adiam a gravação até reiniciar o dispositivo ou o PC. Se isso ocorrer, a varredura para e o app solicita o valor original. A mudança pendente pode não aparecer na leitura atual. Confira no software Intel antes de reiniciar. O app não reinicia o dispositivo.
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

**Quadros** lê CSV local UTF-8 de até 32 MiB com separador vírgula, ponto decimal, pelo menos 100 intervalos positivos, coluna `Application` e `MsBetweenPresents` ou `FrameTime`. Use um processo e uma cadeia de apresentação por arquivo. Campos com vírgulas internas não são suportados. O FPS médio corresponde a 1000 dividido pelo intervalo médio em ms. O 1% low usa a média dos intervalos do 1% mais lento, arredondado para cima. O p99 é o percentil 99 por posto. Repita a mesma cena, duração e resolução para comparar. O TR Tweaks não captura a tela nem instala o PresentMon.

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

### Atualização automática

Ao abrir sem elevação, o TR Tweaks verifica a versão estável no GitHub e instala a atualização após validar o arquivo. A nova versão entra em uso na próxima inicialização. Se a pasta estiver bloqueada ou a rede indisponível, o app tenta novamente ao iniciar. Em **Ajustes**, você pode antecipar a verificação.

## Compilação no Windows

Instale Rust estável MSVC x64, Visual Studio Build Tools com C++ e o Windows SDK. O Cargo usa a pasta target por padrão. Para poupar espaço na unidade do sistema, defina CARGO_TARGET_DIR em outra unidade.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Para gerar o executável de distribuição, use `./build-release.ps1` no PowerShell com a política de execução permitida pelo administrador. O script verifica as proteções do PE e a substituição de caminhos locais. O CI executa ./package-release.ps1 -Preview. Consulte SECURITY.md para assinatura e publicação.

Para incluir as verificações locais de discos e rede, execute `cargo test --release --locked -- --include-ignored`. Os testes de exclusão usam arquivos temporários próprios. O fluxo do GitHub Actions gera um artefato para revisão sem publicar releases. Veja as [instruções para contribuir e auditar as dependências](CONTRIBUTING.md).
