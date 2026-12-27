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

**Novidades da [versão 2.6.2](CHANGELOG.md)** · [Central de atualizações](#central-de-atualizações) · [Comparar desempenho](#medições-por-hardware). [Como atualizar](#como-atualizar) · [Primeira limpeza](#primeira-limpeza) · [Otimização do PC](#otimização-do-pc) · [Dados e atualizações](#dados-locais-e-atualizações)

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

- **Intel integrada ou dedicada** · Monitoramento nativo experimental via DXGI e WDDM. Temperatura, clock do primeiro nó, clock de memória e RPM dependem do driver. Em **Consultar NVIDIA / Intel**, o ajuste experimental exige IGCL com offset em MHz compatível com passos de 15 MHz, leitura de temperatura e contadores de atividade. O aceite de risco é obrigatório. O teste usa Direct3D no adaptador identificado por LUID, com teto de +60 MHz e tentativa de restauração ao parar ou sair. O suporte depende do driver. Validação física Intel pendente.
- **AMD integrada** · Apenas o modo de núcleo oferecido pelo ADLX em estado de fábrica. Exige temperatura válida abaixo de 72 °C ao iniciar. O driver controla a varredura. Ao parar, sair, perder o sensor ou atingir 78 °C, a restauração aguarda a conclusão da operação. Em caso de demora superior a cinco minutos ou falha do driver, confira manualmente no AMD Software. Validação física pendente.
- **AMD Radeon dedicada** · Use **Consultar GPUs compatíveis**. O driver determina a disponibilidade de overclock da GPU, overclock de VRAM ou undervolt. Escolha um único modo, revise o modelo e confirme. O TR Tweaks confere novamente a identidade, as capacidades e o estado da placa antes de solicitar o ajuste ao ADLX. Aguarde a resposta. Um pedido enviado não confirma estabilidade. Mantenha o app aberto. **Restaurar padrão AMD** volta aos padrões do driver quando um modo automático é reconhecido. A restauração não recupera perfis personalizados.
- **NVIDIA GeForce** · Selecione **Consultar NVIDIA / Intel**, confira o modelo e o endereço PCI e escolha **Overclock automático**. Confirme o aviso e a autorização do Windows. O ajuste usa a [NVML do driver NVIDIA](https://github.com/NVIDIA/go-nvml/blob/main/gen/nvml/nvml.h) e uma carga Direct3D 11 interna. Funciona sem MSI Afterburner ou NVIDIA App. O driver precisa permitir a leitura e a gravação do offset gráfico P0. A consulta confirma apenas a leitura. Restaure outros perfis antes de iniciar. Um offset P0 diferente de zero bloqueia a varredura.
- **Como funciona na GeForce** · O TR Tweaks compara os resultados da GPU com os da CPU. Primeiro testa o clock original, depois sobe de 15 em 15 MHz até o menor limite entre o do driver e +60 MHz. Cada etapa exige 12 leituras consecutivas em P0 com carga de pelo menos 50% em até 24 tentativas. A varredura leva cerca de um minuto em condições favoráveis. A partir de 72 °C, interrompe a subida. A 78 °C, em caso de erro ou se perder os sensores, tenta restaurar o offset original. O teste é limitado e não garante estabilidade em jogos. O app não altera tensão, potência, ventoinhas ou VRAM da GeForce.
- **Encerrar o ajuste NVIDIA** · Use **Parar e restaurar** e aguarde a confirmação. Um processo separado monitora a temperatura enquanto o ajuste está ativo, inclusive com o gráfico pausado, e tenta restaurar o clock quando o app fecha. Um valor inesperado de outro programa é preservado. Travamentos do driver, do sistema ou do processo de ajuste podem impedir a restauração. Confira o offset antes de repetir. Não há reaplicação ao iniciar o Windows.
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
