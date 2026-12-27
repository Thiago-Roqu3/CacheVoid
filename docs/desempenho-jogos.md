# CacheVoid e desempenho em jogos

Amostra de oito publicações do [Ingenuo](https://www.youtube.com/@IngenuonoPC/videos). A avaliação usa descrições e capítulos públicos. As legendas vieram vazias. Não validei as gravações integrais nem reproduzi os resultados de bancada. Os tempos indicam onde conferir o assunto.

## Implementado localmente

- [Windows com 8 GB, 09:58](https://www.youtube.com/watch?v=na7CM3uh2wU&t=598s). A Visão geral compara memória comprometida com o limite do sistema. Aos 90% sugere revisar aplicativos e paginação. É um alerta preventivo. Sozinho, não comprova falta de RAM física, uso intenso de disco ou a causa de uma travada. A leitura usa [contadores do Windows](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information). Consulte também [memória virtual](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/introduction-to-the-page-file).
- [Latência e Reflex, 07:09](https://www.youtube.com/watch?v=2cA_D383yy0&t=429s). A descrição compara situações de carga e latência no THE FINALS. Como verificação complementar, o app mostra os Hz configurados na tela principal e abre [Tela avançada](https://support.microsoft.com/en-us/windows/hardware/display-graphics/change-the-refresh-rate-on-your-monitor-in-windows). O número não mede FPS, latência de entrada ou frequência instantânea com VRR. Confira a tela do jogo se usa outro monitor.

## Próximas experiências em ordem de prioridade

1. [Mouse, 08:36](https://www.youtube.com/watch?v=vFrwf9LnIPM&t=516s). O autor relata perda de FPS em CS2 ao mudar de 1.000 para 8.000 Hz. A aceleração já aparece nos ajustes. Proponho medir eventos de movimento recebidos por segundo durante um teste voluntário de 10 s, sem registrar teclas ou coordenadas. Comparar as duas frequências no mesmo cenário. A taxa observada pelo app pode divergir da configurada no dispositivo.
2. [Navegadores, 03:02](https://www.youtube.com/watch?v=WzOrsN0Sw48&t=182s). Comparar CPU média e memória privada por aplicativo em duas janelas de 30 s, com navegador aberto e minimizado. Permitir abrir o Gerenciador de Tarefas. Evitar encerrar processos ou descartar abas automaticamente.
3. [Travadas, 04:06](https://www.youtube.com/watch?v=HmphdNusP_Y&t=246s) e [RAM, 08:29](https://www.youtube.com/watch?v=bui5Du7aKEo&t=509s). Exibir quantidade de módulos, capacidade e velocidade configurada quando o firmware informar. Evitar inferir canais ativos pela contagem de módulos. Comparar tempo de quadro p99 em cenas repetíveis. Não gravar timings na BIOS.
4. [Doze ajustes, 04:33](https://www.youtube.com/watch?v=4YGgk1YPU60&t=273s). Modo de Jogo e energia já existem. Avaliar HAGS separadamente por GPU, driver e jogo, com reinicialização entre estados e opção de voltar. Evitar limitar núcleos pelo MSConfig ou esvaziar memória periodicamente.
5. [Comparação de versões do Windows](https://www.youtube.com/watch?v=IXS75sxIojA). Registrar versão do sistema, driver e estado de virtualização para contextualizar resultados. As instalações comparadas alteram muitas variáveis. Não atribuir todo o ganho a um único ajuste. Manter mudanças de segurança fora da seleção automática.

## Como validar

Usar o mesmo jogo, cena, resolução, limite de FPS, driver e plano. Aquecer shaders antes da coleta. Alternar A e B por pelo menos cinco pares de 60 s. Registrar mediana e dispersão dos tempos de quadro p99, FPS médio e memória comprometida. Separar testes de partida a frio. Se a diferença estiver dentro da variação entre repetições, classificar o resultado como inconclusivo. Nenhuma medição de tempo de quadro substitui uma medição de latência ponta a ponta.