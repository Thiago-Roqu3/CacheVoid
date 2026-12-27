# Segurança do TR Tweaks

## Relate em privado

Use o [formulário privado do GitHub](https://github.com/Thiago-Roqu3/TR-Tweaks/security/advisories/new). Se o formulário estiver indisponível, abra uma issue solicitando um contato privado, sem publicar detalhes técnicos da falha.

Informe a versão do TR Tweaks, a edição do Windows, as permissões usadas, o efeito observado e o resultado esperado. Descreva passos mínimos com arquivos descartáveis. Oculte nomes, caminhos, endereços de rede e informações de contas. Não envie históricos completos, exportações do Registro ou credenciais.

As correções são destinadas à [versão estável mais recente](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest). Ao relatar um problema de versão anterior, indique também se ele ocorre na estável atual, quando for seguro verificar.

## Download e atualização

1. Obtenha o executável ou o ZIP na página de versões do repositório `Thiago-Roqu3/TR-Tweaks`.
2. Compare o resultado de `Get-FileHash .\TRTweaks.exe -Algorithm SHA512` com a linha correspondente em `SHA512.txt`. Se baixou o ZIP, confira também o hash do ZIP antes de extrair.
3. Se houver divergência, interrompa a instalação. Preserve a versão e os hashes para o relato privado.

O binário não tem assinatura Authenticode. O hash e o arquivo vêm da mesma publicação. A comparação detecta divergências, mas não comprova a identidade do publicador de forma independente.

O TR Tweaks verifica e instala atualizações ao abrir. O atualizador consulta a versão estável via HTTPS e valida os metadados do arquivo, o tamanho até 32 MiB, o cabeçalho PE x64, o SHA-256 do GitHub para o manifesto e o executável e o SHA-512 do executável listado em `SHA512.txt`. Manifestos ausentes, entradas duplicadas ou tamanhos divergentes interrompem a atualização. A troca automática exige o repositório oficial configurado na compilação e execução sem elevação. O aplicativo guarda um `.bak` na pasta do executável e não inicia o download como processo.

Se a troca falhar, confira o aviso em Ajustes. Para recuperar a versão anterior, encerre todas as instâncias, preserve o arquivo atual e restaure a cópia `.bak` com o nome do executável. Confira o hash da versão correspondente antes de abrir.

## Privilégios e recuperação

| Operação | Cuidados |
|---|---|
| Análise e limpeza | Use uma conta normal. Revise inclusive itens ocultos por filtros. A exclusão é permanente. Mantenha cópias independentes dos seus arquivos. |
| Inicialização | Confira o nome, o caminho e o escopo. Reative a entrada pela mesma tela quando compatível. |
| Ajustes e energia | Preserve os backups para restaurar. Uma falha pode interromper um lote após alterações parciais. |
| TCP e DNS | A conexão pode cair. Evite modificar uma rede administrada ou da qual dependa uma sessão remota. |
| VBS e mitigações de CPU | Mantenha as proteções ativas. Desativá-las afeta todas as contas e reduz a segurança. A restauração das configurações do app exige reinicialização e depende das políticas do dispositivo. |
| SFC e DISM | Use somente quando necessário. O aplicativo não desfaz reparos nem limpeza de componentes. |

A limpeza revalida a seleção, recusa pontos de nova análise e usa identificadores de arquivo do Windows durante a remoção. Arquivos em uso, mudanças simultâneas ou permissões insuficientes podem resultar em limpeza parcial. A classificação automática de caches pode errar.

## Dados e rede

A central de atualizações usa o serviço Windows Update configurado. A consulta de BIOS usa HTTPS da ASUS para o modelo compatível. O ZIP é comparado com o digest publicado pelo próprio fabricante e nunca é executado. Exportações de drivers e o manifesto de dispositivos ficam em pastas TRTweaks-Backup em Arquivos de Programas. Preserve os backups até validar a instalação. Não compartilhe o manifesto, pois IDs de dispositivos podem incluir identificadores exclusivos.

Preferências, exclusões, dados de reversão, downloads e demais backups locais ficam em `%LOCALAPPDATA%\TR Tweaks`. A pasta pode conter caminhos, configurações de rede e informações de aplicativos. Preserve-a até concluir as restaurações. Evite pastas compartilhadas para o executável e os dados.

A análise de armazenamento é local. O painel de hardware consulta o Windows, sensores disponíveis e, em máquinas NVIDIA compatíveis, o nvidia-smi do sistema. A comparação lê nomes de processos e contadores de uso. O teste do mouse conta eventos de movimento na janela. Os CSVs de desempenho são lidos localmente mediante solicitação. A opção Salvar A persiste médias e data em before.json. O arquivo `driver-rollback.json` guarda os dados de reversão mais recentes por dispositivo. O app pode recuperar esses dados do antigo `device-history.json`. Novas limpezas não gravam relatórios. Arquivos de versões anteriores são preservados. Demais medições ficam na memória durante a sessão. A consulta de atualizações utiliza o GitHub. O teste de DNS envia consultas de `example.com` aos servidores selecionados via UDP 53, sem criptografia. Os servidores podem observar o IP de origem. Reparos do Windows podem baixar componentes. Consulte o [guia de uso](README.md) para limites e opções.

## Compilação de distribuição

O script `build-release.ps1` aplica a configuração do compilador e verifica os indicadores CFG, DEP e ASLR de alta entropia no executável. A compilação remove símbolos e substitui caminhos locais por prefixos neutros. A redução de metadados não impede a engenharia reversa. Nunca inclua senhas, tokens ou chaves privadas no aplicativo.

## Verificações do projeto

A integração contínua executa formatação, Clippy, testes de depuração e release e auditoria do `Cargo.lock` pelo RustSec. A auditoria cobre avisos conhecidos nas dependências. Os testes usam dados temporários e simulações para alterações sensíveis. Consulte [CONTRIBUTING.md](CONTRIBUTING.md) para reproduzir as verificações.
