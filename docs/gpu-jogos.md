# Ajustes de GPU por jogo

Comece com o jogo aberto em **Otimização do PC → GPU → Otimizações avançadas de GPU**. Clique em **Diagnosticar memória e GPUs** e compare o PID com o da guia Detalhes do Gerenciador de Tarefas. A amostra de meio segundo lista até cinco combinações de processo e adaptador com atividade 3D. Ela considera o motor 3D mais ocupado de cada combinação e associa os contadores por PID, adaptador e nó físico. Um traço indica ausência de leitura.

A memória dedicada e compartilhada atribuída ao processo pelos contadores do Windows é uma estimativa momentânea. Recursos compartilhados podem aparecer em mais de um processo. Evite somar as linhas. A memória compartilhada máxima do adaptador é um limite. Para investigar travadas ao entrar em outra área, teste texturas um nível abaixo e repita a cena.

## Escolher a GPU no Windows

1. Em um PC com duas ou mais GPUs, copie o caminho completo do executável local que renderiza o jogo. Feche o jogo.
2. Em **GPU de alto desempenho por jogo**, cole o caminho e clique em **Revisar preferência**. Compare os valores e só então use **Salvar backup e preferir alto desempenho**. A mudança pode aumentar o consumo na bateria. Em PCs com uma GPU, a preferência em geral não traz benefício.
3. Reabra o jogo e atualize o diagnóstico. O Windows escolhe o adaptador de alto desempenho. O jogo pode escolher outro adaptador. A verificação da gravação confirma apenas a preferência.
4. Para desfazer, revise o mesmo caminho e escolha **Restaurar preferência original**. Isso também funciona após desinstalar o jogo. Se houver conflito com uma alteração externa, o app preserva o backup e recusa a sobrescrita.

O aplicativo não inicia nem modifica o executável. A preferência é da conta atual. A gravação ajusta apenas `GpuPreference` no valor do executável em `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`, conserva as outras opções e protege o backup com DPAPI. A estrutura do Registro é um detalhe do Windows. Confira o resultado em [Sistema → Tela → Gráficos](https://support.microsoft.com/pt-br/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11), sobretudo após atualizações. No Windows 11, também vale comparar a otimização em janela para jogos DirectX 10 e 11.

## Escolher um ajuste do driver

Feche jogos e outros editores de perfis. Leia o perfil no painel do fabricante. Cada atalho substitui a seleção pendente. Confira as linhas antes de aplicar. Se houver backup, restaure no mesmo perfil, GPU e versão de driver antes de testar outra combinação ou atualizar o driver.

| Fabricante | O que o atalho seleciona | O que testar no jogo ou no software do fabricante |
|---|---|---|
| NVIDIA | Ativa o cache se estiver desligado. No perfil global, oferece o [padrão do SDK](https://github.com/NVIDIA/nvapi/blob/main/NvApiDriverSettings.h) quando o tamanho estiver ilimitado. Preserva os limites finitos. | Priorize [Reflex](https://www.nvidia.com/en-us/geforce/guides/system-latency-optimization-guide/) em jogos compatíveis. Compare DLSS Qualidade com nativo. Em jogos sem gerador ativo, confira [Smooth Motion](https://www.nvidia.com/en-us/geforce/news/nvidia-app-global-dlss-overrides-rtx-40-series-smooth-motion/) em hardware compatível. Para reduzir uso em segundo plano, teste 30 FPS no controle de segundo plano do driver. |
| AMD | Seleciona só o Anti-Lag clássico global se a leitura confirmar que o Chill está desligado. Preserva os filtros e o Boost. | Priorize [Anti-Lag 2](https://www.amd.com/en/products/software/adrenalin/radeon-software-anti-lag.html) no jogo quando houver suporte. Compare FSR sem [RSR](https://www.amd.com/en/products/software/adrenalin/radeon-super-resolution.html). Avalie AFMF separadamente. Em integradas, comece com [UMA automática](https://www.amd.com/en/resources/support-articles/faqs/PA-280.html). |
| Intel | Seleciona a baixa latência global do adaptador sem Boost se o controle estiver desligado e sem conflito. Em dedicadas, o painel consulta o Resizable BAR via IGCL. | Para DX9 e DX11, compare a baixa latência do driver. Em DX12, procure [XeLL](https://www.intel.com/content/www/us/en/developer/articles/technical/xess2-whitepaper.html) e teste XeSS Qualidade. Se o estado do [Resizable BAR](https://www.intel.com/content/www/us/en/support/articles/000092416/graphics.html) for desconhecido, confirme no software Intel. |

Os atalhos respeitam a disponibilidade do driver e podem ficar ocultos quando nenhuma mudança for aplicável. Não há alteração de BIOS, clocks, tensão ou ventoinhas neste fluxo.

## Shaders

O diagnóstico consulta a versão do Windows, o modelo e o driver de cada adaptador. A [tabela da Microsoft](https://devblogs.microsoft.com/directx/advanced-shader-delivery-is-available-now-across-hardware/) indica Windows 11 24H2 ou superior. O app reconhece RTX com driver 621.01 ou superior e Arc B570/B580 com driver a partir de 32.0.101.9150. Confirme manualmente os Core Ultra séries 2 e 3 e as Radeon RDNA 1 a 4 com Adrenalin 26.6.1 ou superior. O número de versão do Windows para o driver AMD difere da versão do Adrenalin.

A loja e o jogo precisam participar do Advanced Shader Delivery. O diagnóstico não baixa shaders nem verifica se foram entregues. A [recompilação DX12 no NVIDIA App](https://www.nvidia.com/en-us/geforce/news/nvidia-app-dlss-4-5-dynamic-multi-frame-generation-available-now/) é uma opção separada. A primeira execução ainda pode compilar shaders. Com menos de 10 GiB livres no volume do perfil, o TR Tweaks exibe um aviso preventivo. Esse valor é uma referência do aplicativo. Preserve os caches durante a comparação.

## Como comparar as capturas

Em **Visão geral → Quadros**, importe duas capturas do [PresentMon](https://github.com/GameTechDev/PresentMon/blob/main/README-CaptureApplication.md) do mesmo jogo. Use uma cadeia de apresentação e um processo por arquivo. Compare primeiro com a geração desligada. Repita o percurso mais de uma vez, alternando a ordem dos testes e mantendo a mesma resolução, alimentação e duração. Separe o primeiro carregamento dos demais.

- A tabela usa uma base de tempo por arquivo. `MsBetweenPresents` mede intervalos entre apresentações e tem preferência quando o CSV inclui também o intervalo da aplicação. `FrameTime` e `MsBetweenAppStart` são intervalos da aplicação. Use a mesma coluna nos dois arquivos.
- O app aceita CPU e GPU com e sem o prefixo `Ms`. As médias exigem amostras completas. Os trabalhos podem se sobrepor.
- Com `FrameType`, o leitor reconhece `Application`, `AMD AFMF`, `AMD FSR-FG`, `Intel XeSS-FG` e `Repeated` conforme a [saída do PresentMon](https://github.com/GameTechDev/PresentMon/blob/main/PresentMon/CsvOutput.cpp). As contagens consideram as linhas identificadas. A tabela exclui as geradas e repetidas. A ausência de identificação não comprova que a geração estava desligada.
- O FPS exibido exige pelo menos 100 durações de exibição positivas. O indicador de clique usa apenas as amostras positivas de clique até a tela. Uma melhora no FPS exibido por si só não demonstra menor latência.
- Compare FPS, 1% low e p99. Menor p99 indica menos demora nos intervalos mais longos. Se a diferença for menor que a variação entre rodadas, considere o resultado inconclusivo.
