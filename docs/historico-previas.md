# TR Tweaks 2.7.0

## Histórico das 17 versões de prévia

Abra uma versão para consultar as notas publicadas na época. Os testes, as instruções de instalação e a disponibilidade de recursos em cada seção se referem àquela prévia. O overclock automático e a reaplicação dos perfis combinados foram suspensos na 2.6.8 e continuam desativados na 2.7.0.

<details>
<summary><strong>2.6.14</strong> · CPU, RAM, Registro e PowerShell</summary>

[Notas originais de TR Tweaks 2.6.14 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.14-preview.1)

## CPU, RAM, Registro e PowerShell

Abra **Otimização do PC → Avançado**. Os quatro painéis permitem revisar dez ajustes individuais. Cada alteração exige confirmação e salva o estado anterior antes da gravação.

- **CPU** mostra núcleos, grupos de cache, estacionamento e os parâmetros de energia. Permite ativar o Modo de Jogo, permitir a detecção automática e comparar com o plano Equilibrado existente.
- **RAM** acompanha memória disponível, comprometimento, picos e pools do kernel. Consulta módulos e paginação. Permite testar compactação e combinação de páginas separadamente.
- **Registro** audita dez valores e permite desativar a captura de jogos ou reverter os valores 1 de DisablePagingExecutive e LargeSystemCache para 0. A auditoria sinaliza a combinação 3/3 das mitigações de CPU sem alterar proteções.
- **PowerShell** consulta serviços, contadores, eventos WHEA e os seis processos com mais memória privada. Permite testar pré-busca e pré-inicialização de aplicativos.

Use **Restaurar** no cartão correspondente. Os painéis não aplicam ajustes ao abrir, não limpam a RAM, não encerram processos e não alteram o overclock.

## Validação

Passaram 188 testes em Debug e 188 em Release. Também passaram três testes locais de leitura em Release, com consulta aos dez ajustes, inventário de memória e GPU e duas coletas de desempenho de 30 segundos. O ciclo de gravação e restauração foi verificado em uma chave temporária do Registro do usuário. Os testes de alteração do MMAgent usaram simulação. Não foram alteradas as configurações reais do computador para medir ganho de FPS.

## Download

Prévia portátil para Windows x64 sem assinatura digital, instalação ou atualização automática. O ZIP contém o executável e a documentação. Confira o SHA-512 do arquivo baixado com SHA512.txt.

</details>

<details>
<summary><strong>2.6.13</strong> · Otimizações avançadas de GPU</summary>

[Notas originais de TR Tweaks 2.6.13 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.13-preview.1)

## Otimizações avançadas de GPU

Em **Otimização do PC → GPU**, use **Diagnosticar memória e GPUs** para consultar a arquitetura UMA, a memória dedicada, o limite de memória compartilhada, a RAM disponível e o espaço livre no disco do perfil.

- **Radeon integrada e dedicada** ganha um painel ADLX com redução de filtros forçados, Radeon Anti-Lag e Radeon Boost opcionais. O app consulta Chill, FRTC, Enhanced Sync e RSR. Boost pode reduzir a resolução em movimento em jogos compatíveis.
- **Intel integrada e dedicada** ganha controles de nitidez e tesselação adaptativa quando o driver oferece valores reversíveis, além da seleção para reduzir a carga dos filtros.
- **NVIDIA** ganha redução de filtros por aplicativo. NVIDIA e Intel recebem mais opções de limite de FPS, incluindo 40, 48, 72 e 141 FPS quando disponíveis.

Revise a seleção e confirme antes de aplicar. Os backups são separados por adaptador ou perfil e versão do driver. Restaure antes de atualizar o driver. A integração não altera o overclock, o firmware ou a reserva de memória.

## Validação

182 testes passaram em Debug e em Release, além de nove verificações locais em Release. Na RTX 4060, o teste gravou dois ajustes de filtragem e o limite de 141 FPS no perfil do Rocket League, verificou o backup e restaurou o estado anterior. Os testes AMD e Intel de alteração e restauração foram simulados. A validação em hardware dessas marcas está pendente. Não foram medidos ganhos de FPS em jogos.

Prévia portátil para Windows x64 sem assinatura digital. O ZIP contém o executável e a documentação. Confira os arquivos com SHA512.txt.

</details>

<details>
<summary><strong>2.6.12</strong> · Perfis de otimização gráfica</summary>

[Notas originais de TR Tweaks 2.6.12 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.12-preview.1)

## Perfis de otimização automática

Em **Otimização do PC → GPU**, leia a placa ou o perfil no painel da fabricante.

Os botões **Desempenho**, **Equilibrado** e **Qualidade** substituem a seleção pendente no painel da fabricante. **Limpar seleção** descarta as escolhas pendentes. Confira os valores antes de salvar o backup e aplicar. Para trocar de perfil após aplicar, restaure primeiro o backup original.

| GPU | Desempenho | Equilibrado | Qualidade |
|---|---|---|---|
| NVIDIA | Filtragem de alto desempenho e otimizações anisotrópicas | Filtragem de qualidade com otimizações desligadas | Alta qualidade e bloqueio de LOD negativo |
| Intel | Filtragem de desempenho e ritmo competitivo | Filtragem equilibrada e ritmo sem suavização | Filtragem de qualidade, anisotrópico 16× e suavização máxima do ritmo |
| AMD | Cache de shaders e otimização de texturas | Apenas cache de shaders | Cache de shaders e tesselação 32 |

Na NVIDIA, os três perfis também selecionam o cache de shaders. NVIDIA e Intel pulam valores incompatíveis ou já aplicados. Os ajustes AMD são experimentais e o driver pode ignorá-los. Os perfis não alteram clocks, potência ou ventoinhas. O resultado varia conforme o jogo.

## Validação

176 testes automáticos aprovados em Debug e Release. Na RTX 4060 foram realizados 12 ciclos de aplicação e reversão em memória, sem gravação permanente. Os perfis AMD e Intel foram testados por simulação, sem validação em placas físicas dessas fabricantes.

Prévia portátil Windows x64 sem assinatura digital. Confira os arquivos com SHA512.txt.

</details>

<details>
<summary><strong>2.6.11</strong> · Perfis 3D da Intel</summary>

[Notas originais de TR Tweaks 2.6.11 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.11-preview.1)

## Tweaks Intel • Perfil 3D

Em **Otimização do PC → GPU → Tweaks Intel • Perfil 3D**, clique em **Ler GPUs Intel** e selecione a GPU integrada ou dedicada. O painel consulta a [Intel Graphics Control Library](https://intel.github.io/drivers.gpu.control-library/Control/api.html) instalada com o driver.

- Até sete ajustes globais por adaptador, conforme o driver. Filtragem de texturas, filtro anisotrópico, CMAA, MSAA, ritmo de quadros, baixa latência e limite de FPS.
- Todas as opções começam em **Manter**. Feche jogos e outros editores antes de aplicar. O perfil pode afetar vários jogos, a qualidade de imagem e o consumo.
- **Salvar backup e aplicar** pede confirmação, guarda os originais por GPU e versão do driver e verifica os valores em nova sessão. Em caso de falha parcial, o app tenta desfazer as mudanças. Conflitos com valores externos interrompem a restauração e preservam o backup.
- Use **Restaurar perfil original** antes de trocar o driver, mudar a placa de slot ou aplicar uma nova seleção.

Os tweaks AMD e NVIDIA permanecem disponíveis. O overclock automático continua desativado.

## Validação e distribuição

**A gravação em GPUs Intel físicas ainda não foi validada.** Foram testados dois adaptadores simulados, 14 ciclos de leitura, escrita e restauração na interface nativa, backups em chaves temporárias do Registro e falhas simuladas. No PC de teste com RTX 4060, a detecção não ofereceu ajustes Intel.

173 testes automáticos passaram em Debug e em Release. Seis verificações locais adicionais passaram em Release.

Prévia portátil para Windows x64 sem assinatura digital, fora do canal estável. O ZIP inclui a documentação. Verifique a integridade com SHA512.txt.

</details>

<details>
<summary><strong>2.6.10</strong> · Correção e restauração de perfis NVIDIA</summary>

[Notas originais de TR Tweaks 2.6.10 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.10-preview.1)

## Tweaks NVIDIA • Perfis 3D

O TR Tweaks agora verifica se o backup continua intacto depois de gravar os ajustes no driver. Se o backup desaparecer durante a gravação, o app tenta recriá-lo e desfazer as mudanças. Se outro programa substituir o backup, o app preserva o novo registro e avisa sobre o problema.

Se a gravação do backup em disco falhar, a aplicação para antes de salvar o perfil e o app tenta remover a cópia não utilizada.

Em **Otimização do PC → GPU → Tweaks NVIDIA • Perfis 3D**, escolha o perfil e use **Ler perfil**. Feche jogos e outros editores antes de aplicar. Use **Restaurar perfil original** antes de atualizar o driver.

## Testes

- **RTX 4060 com driver 621.47**. Em Debug e Release, o teste gravou LOD e FXAA no perfil do Rocket League, releu o backup do Registro e restaurou o valor personalizado de LOD e a herança do FXAA. Uma leitura independente confirmou que os valores e as origens voltaram ao estado inicial.
- Os seis perfis do painel também passaram pela leitura e por 88 mudanças reversíveis em memória. A gravação persistente ficou restrita aos dois ajustes do Rocket League. O overclock automático continua desativado.
- 164 testes automáticos aprovados em cada compilação. Os testes com falhas simuladas cobrem perda ou substituição do backup e retomada da restauração interrompida.

## Distribuição

Prévia portátil para Windows x64 sem assinatura digital, fora do canal estável. O ZIP inclui o executável e a documentação. Confira os arquivos com SHA512.txt.

</details>

<details>
<summary><strong>2.6.9</strong> · Perfis 3D da NVIDIA</summary>

[Notas originais de TR Tweaks 2.6.9 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.9-preview.1)

## Tweaks NVIDIA • Perfis 3D

Em **Otimização do PC → GPU**, abra **Tweaks NVIDIA • Perfis 3D**, escolha o perfil e clique em **Ler perfil**. A integração usa diretamente a NVAPI do driver, sem instalar o Profile Inspector.

- Até 15 opções globais e 16 por aplicativo, conforme o driver. O painel inclui texturas, antisserrilhado, cache de shaders, gerenciamento de energia, OpenGL, sincronização vertical e limite de FPS.
- O perfil global afeta os aplicativos que herdam seus valores. Para limitar as alterações, escolha um perfil existente de Counter-Strike 2, Fortnite, Rocket League, Valorant ou Valve Steam WebHelper.
- Todos os ajustes começam em **Manter**. As alterações podem afetar qualidade, consumo e uso de disco. Feche jogos e editores de perfis antes de aplicar.

## Backup e restauração

**Salvar backup e aplicar** testa as alterações e a reversão em memória, guarda os valores originais antes de gravar e confere o resultado em uma nova sessão. Use **Restaurar perfil original** antes de atualizar o driver. O backup é separado por perfil e versão do driver, preserva ajustes herdados e fica disponível em caso de conflito.

Os tweaks AMD permanecem disponíveis. O overclock automático continua desativado.

## Validação e distribuição

161 testes aprovados em Debug e Release. Na RTX 4060, leitura de seis perfis e 88 alterações revertidas em memória. A gravação persistente e a recuperação após falha foram testadas com driver simulado e chaves temporárias. A gravação persistente em hardware real permanece sem validação.

Prévia portátil Windows x64 sem assinatura digital, fora do canal estável. O ZIP inclui o executável e a documentação. Confira os arquivos com SHA512.txt.

</details>

<details>
<summary><strong>2.6.8</strong> · Ajustes Radeon e suspensão do overclock automático</summary>

[Notas originais de TR Tweaks 2.6.8 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.8-preview.1)

## Tweaks AMD Radeon

Em **Otimização do PC → GPU → Tweaks AMD Radeon • Registro**, clique em **Detectar placas AMD**, escolha a Radeon e selecione os ajustes. As 12 opções começam desmarcadas e abrangem texturas, tesselação, cache de shaders, Main3D, memória e energia.

- **Salvar backup e aplicar** registra os valores originais da placa e do driver antes da gravação. A proteção térmica permanece intacta.
- Use **Restaurar valores originais** antes de trocar de perfil ou atualizar o driver. O app preserva alterações externas e mantém o backup se a restauração for parcial.
- As mudanças afetam todas as contas. Reinicie após aplicar ou restaurar. O efeito depende do driver e pode afetar a estabilidade, a qualidade de imagem e o consumo.

## Perfis de GPU

O overclock automático do núcleo e da VRAM e o modo combinado estão desativados na 2.6.8. Os perfis combinados anteriores permanecem salvos sem reaplicação. Se a inicialização do Windows ainda usar uma versão portátil anterior, desmarque a opção de reaplicação nessa versão antes de trocar o executável.

Eficiência energética, ventoinhas e undervolt continuam disponíveis conforme o suporte do driver. A revalidação dos perfis de eficiência identifica conflitos e informa quando os critérios de desempenho, consumo ou eficiência impedem a ativação.

## Testes e distribuição

154 testes aprovados em Debug e Release. Testes de Registro em chaves temporárias, com restauração, interrupções e conflitos. Validação física dos ajustes em Radeon pendente.

Prévia portátil para Windows x64, sem assinatura digital e fora do canal estável. Baixe o ZIP para obter o executável e a documentação ou use o executável avulso. Confira os arquivos com SHA512.txt.

</details>

<details>
<summary><strong>2.6.7</strong> · Perfis por GPU e inicialização</summary>

[Notas originais de TR Tweaks 2.6.7 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.7-preview.1)

## Perfis por GPU e reaplicação ao entrar no Windows

1. Em **Otimização do PC → GPU**, execute **Automático combinado** ou **Eficiência automática**. Com o resultado confirmado e ativo, clique em **Salvar melhor perfil**. Cada GPU pode ter um perfil.
2. Marque **Reaplicar ao entrar no Windows** para as GPUs desejadas. A opção vem desativada. Mantenha o executável em uma pasta local fixa.
3. Ao entrar no Windows, autorize o UAC e confirme o teste. O app identifica a GPU e o driver, verifica os limites e mede novamente o desempenho e o consumo até a etapa salva. As verificações ocorrem em sequência. Uma falha na validação suspende novas tentativas automáticas para a placa afetada.
4. Use **Parar e restaurar** para encerrar a sessão. Desmarque a opção para desativar o início automático. Após mudança de driver, faça uma nova varredura.

A medição para aos 72 °C. O aplicativo tenta restaurar os controles aos 78 °C em sessão ativa, ao parar ou ao sair. Salve seu trabalho e desative outros ajustes. Travamentos podem impedir a restauração.

### Validação

Na RTX 4060 com driver 621.47, o teste gravou e releu um perfil temporário, revalidou a combinação de +60 MHz no núcleo, offset NVML de +60 MHz na VRAM e limite de 92 W. O consumo mediano caiu de 103,81 W para 91,66 W, preservando 97,7% do desempenho sintético nesta execução. Confirmamos a restauração de 115 W, dos offsets zerados e da ventilação automática. Resultados variam por GPU e carga.

Passaram 139 testes regulares e cinco verificações na RTX 4060. Testamos a lógica da entrada de inicialização em memória. A entrada real no Windows e o hardware AMD e Intel ainda precisam de validação.

Prévia portátil para Windows x64 sem assinatura digital, fora da atualização automática. Confira SHA512.txt, faça backup do perfil e extraia o ZIP.

</details>

<details>
<summary><strong>2.6.6</strong> · Modo combinado para GPU</summary>

[Notas originais de TR Tweaks 2.6.6 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.6-preview.1)

## Automático combinado

Em **Otimização do PC → GPU**, consulte as placas e escolha **Automático combinado**. O recurso exige controle de núcleo, VRAM dedicada, potência e ventilação na mesma GPU NVIDIA, AMD ou Intel. A disponibilidade depende do modelo e do driver.

- O teste Direct3D verifica cálculos e blocos de memória. Compara até quatro combinações com o perfil original e repete a melhor por desempenho por watt. Para ativá-la, exige pelo menos 95% do desempenho inicial, 2% de economia e 2% de ganho por watt nas duas medições.
- A medição para aos 72 °C. O app tenta restaurar os quatro controles ao encerrar, detectar falha ou atingir 78 °C na sessão ativa. O ajuste aguarda a confirmação do limite de potência antes de subir os clocks.
- Salve o trabalho e feche outros controladores. Travamentos podem impedir a restauração. Na Intel, confira o perfil antes de reiniciar se o driver adiar o ajuste da VRAM.

### Validação

Na GeForce RTX 4060 com driver 621.47, a confirmação usou +60 MHz no núcleo, offset NVML de +60 MHz na VRAM e limite de 92 W. A mediana de consumo caiu de 98,65 W para 91,59 W. O desempenho sintético aumentou 8,6% nesta execução. Os resultados variam e não preveem FPS em jogos. Confirmamos a restauração dos offsets, do limite de 115 W e da ventilação automática.

Passaram 135 testes regulares e cinco testes adicionais na RTX 4060. Validação física em AMD e Intel pendente.

Prévia portátil para Windows x64 sem assinatura digital, fora da atualização automática. Confira SHA512.txt, faça backup do perfil e extraia o ZIP.

</details>

<details>
<summary><strong>2.6.5</strong> · Eficiência em AMD e Intel</summary>

[Notas originais de TR Tweaks 2.6.5 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.5-preview.1)

## Eficiência automática para GPUs AMD e Intel

- Em **Otimização do PC → GPU**, use **Consultar NVIDIA / Intel** ou **Consultar GPUs compatíveis** na seção AMD Radeon. Escolha **Eficiência automática** na placa desejada.
- O recurso atende GPUs integradas e dedicadas quando o driver oferece controle de potência da GPU, perfil original, identificação e telemetria compatíveis. O AMD ADLX usa percentuais do limite de fábrica. O Intel IGCL usa o limite sustentado em watts. O modo preserva tensão, clocks, ventoinhas e limites da CPU.
- A varredura Direct3D testa reduções de até 20% no limite. A melhor opção precisa confirmar pelo menos 95% do desempenho inicial, 2% de economia e 2% de ganho por watt. O teste sintético não prevê FPS em jogos.
- A medição para aos 72 °C. O app tenta restaurar o limite original aos 78 °C na sessão ativa, ao parar ou ao sair. Salve seu trabalho, desative outros ajustes e confira o driver se houver travamento ou falha na restauração.
- **Validação em hardware AMD e Intel pendente.** Passaram 132 testes regulares e quatro verificações adicionais na GeForce RTX 4060 com ajustes de fábrica.
- Prévia portátil sem assinatura digital. Faça backup do perfil, confira SHA512.txt e extraia o ZIP. Fora do canal de atualização automática.

</details>

<details>
<summary><strong>2.6.4</strong> · Eficiência NVIDIA e correção de VRAM</summary>

[Notas originais de TR Tweaks 2.6.4 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.4-preview.1)

## Eficiência automática NVIDIA e correção de VRAM
- Em Otimização do PC → GPU → Consultar NVIDIA / Intel, escolha Eficiência automática. A varredura mede o desempenho por watt em Direct3D. Testa limites de potência até 20% menores e exige confirmação com pelo menos 95% do desempenho inicial. O modo não grava tensão ou offsets.
- Ao encerrar, o app tenta recuperar o limite de fábrica. A medição para aos 72 °C. Na sessão ativa, a proteção térmica atua aos 78 °C. Salve seu trabalho, feche outros controladores e confira o driver em caso de falha.
- VRAM GeForce agora usa offsets pares de 14, 30, 44 e 60 MHz para evitar o erro de restauração causado pelo arredondamento do driver. Recomendamos substituir a prévia 2.6.3.
- Teste em uma RTX 4060 com driver 621.47. A confirmação com limite de 92 W registrou 91,8 W frente a 101,7 W com o limite original de 115 W. Desempenho de 96,4% no teste sintético. Os resultados variam por GPU e carga. O limite original foi restaurado.
- 127 testes regulares e quatro testes adicionais passaram.
- Prévia portátil sem assinatura digital. Faça backup do perfil, confira SHA512.txt e extraia o ZIP. Fora do canal de atualização automática.

</details>

<details>
<summary><strong>2.6.3</strong> · Controles experimentais de GPU</summary>

[Notas originais de TR Tweaks 2.6.3 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.3-preview.1)

## GPU • ajustes experimentais por sessão
- NVIDIA GeForce via NVML oferece overclock de VRAM e perfil de ventoinha. Undervolt indisponível nesta integração.
- AMD Radeon via ADLX usa modos automáticos de VRAM dedicada e undervolt, além de elevação do mínimo de ventoinha quando disponível. A restauração aguarda o driver.
- Intel via IGCL permite ajustes quando o driver expõe faixas e unidades compatíveis. VRAM dedicada, redução do limite de tensão apenas se aceitar valores negativos e perfil de ventoinha. A VRAM pode ficar com alteração pendente se o driver exigir reinício. Confira o estado antes de reiniciar.
- Um ajuste por sessão. Salve o trabalho, restaure o perfil de fábrica e feche outros controladores. Risco de instabilidade, perda de dados e falha de restauração. Leia o README.
- 123 testes regulares e três adicionais passaram. Testes físicos em RTX 4060 com valores originais. Sem validação de novas gravações em hardware ou testes físicos AMD e Intel.
- Prévia portátil sem assinatura digital. Faça backup do perfil, confira SHA512.txt e extraia o ZIP. Fora do canal de atualização automática.

</details>

<details>
<summary><strong>2.6.2</strong> · GPUs integradas e dedicadas</summary>

[Notas originais de TR Tweaks 2.6.2 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.2-preview.1)

- Intel integrada e dedicada via IGCL. Ajuste experimental de frequência do núcleo em passos de 15 MHz até +60 MHz em drivers compatíveis, com teste Direct3D e monitoramento térmico.
- AMD integrada via ADLX. Requer suporte explícito ao modo automático de núcleo. A parada e a restauração aguardam o driver. Em caso de falha ou tempo excedido, confira o estado no AMD Software.
- Sem validação física Intel ou AMD. Salve seu trabalho e restaure os perfis antes de iniciar. Há risco de instabilidade, perda de dados e falha de restauração.
- 118 testes regulares aprovados. RTX 4060 sem overclock teve 11/12 leituras válidas na primeira execução e 12/12 nas duas repetições.
- Prévia portátil sem assinatura digital. Faça backup do perfil, confira SHA512.txt e extraia o ZIP. Fora do canal de atualização automática.

</details>

<details>
<summary><strong>2.6.1</strong> · Monitoramento e testes por sessão</summary>

[Notas originais de TR Tweaks 2.6.1 Preview 1](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.1-preview.1)

- GeForce compatível com NVML ganha overclock P0 por sessão, com confirmação, carga Direct3D e restauração. Teste em RTX 4060 chegou a +60 MHz e retornou ao offset zero. Não garante estabilidade. Salve seu trabalho, restaure o perfil original e feche o Afterburner antes de iniciar.
- Intel integrada e dedicada recebe monitoramento experimental por DXGI/WDDM. Sensores dependem do driver. Sem overclock Intel. Testes Intel simulados, sem validação física Intel ou Radeon.
- Prévia portátil sem assinatura digital. Faça backup do perfil, confira SHA512.txt e extraia o ZIP. Fora do canal de atualização automática.

</details>

<details>
<summary><strong>2.6.0</strong> · GPU e manutenção do sistema</summary>

[Notas originais de TR Tweaks 2.6.0 Preview 1 • GPU e manutenção](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.6.0-preview.1)

## Novidades
- Painel de GPU com histórico de 120 amostras e comparação de 15 amostras.
- Radeon compatível com ADLX oferece overclock automático do núcleo ou da VRAM e undervolt com confirmação explícita. Esses ajustes ainda não foram validados em hardware AMD e podem causar instabilidade.
- GeForce conta com monitoramento. O ajuste de clocks continua no NVIDIA App ou MSI Afterburner.
- Novas políticas para Game DVR, Widgets e pesquisa na nuvem, além de análise via PowerShell, ReTrim e limpeza do cache de Otimização de Entrega.

## Instalação
Prévia portátil x64 sem assinatura digital, fora do canal de atualização automática. Faça backup do perfil compartilhado com a versão estável antes de usar. Confira o SHA-512 em SHA512.txt e extraia o ZIP antes de executar.

## Validação
111 testes regulares e 8 adicionais passaram. Monitoramento verificado em RTX 4060. Nenhum overclock foi aplicado nos testes.

</details>

<details>
<summary><strong>2.5.2</strong> · Comparação de DNS</summary>

[Notas originais de TR Tweaks 2.5.2 Preview 1 • DNS rápido](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.5.2-preview.1)

## Comparação de DNS mais rápida

- **Testar visíveis** compara os perfis filtrados com três consultas por IP e até 16 endereços simultâneos.
- **Validar** mede só o perfil escolhido. Para aplicar, cada IP precisa responder corretamente pelo menos nove vezes em dez. Use **Completo** para validar toda a lista visível.
- O ranking considera a disponibilidade do DNS secundário e a mediana do primário. A comparação curta não determina a estabilidade a longo prazo.
- A troca de DNS continua exigindo revisão e confirmação.

## Instalação

Prévia portátil para Windows x64, sem assinatura Authenticode, instalação automática ou atualização automática. Confira o SHA-512, extraia o ZIP e abra TRTweaks.exe sem elevação. A prévia compartilha o perfil local do TR Tweaks. Preserve seus backups.

</details>

<details>
<summary><strong>2.5.1</strong> · Segurança, painel e pesquisa</summary>

[Notas originais de TR Tweaks 2.5.1 Preview 1 • Windows x64](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/tag/v2.5.1-preview.1)

Prévia portátil para testes. Inclui o novo painel e busca da 2.5.0, revisão de exclusões ocultas, elevação por tarefa, recuperação de ajustes e consulta DNS por HTTPS. Sem assinatura Authenticode, instalação ou atualização automática. Usa o mesmo perfil local. Preserve seus backups. Extraia o ZIP e abra TRTweaks.exe sem elevação. Confira o SHA-512 antes de executar. A versão estável continua disponível em Releases.

</details>
