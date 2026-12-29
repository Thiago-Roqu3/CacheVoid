# Segurança do TR Tweaks

## Relate em privado

Use o [formulário privado do GitHub](https://github.com/Thiago-Roqu3/TR-Tweaks/security/advisories/new). Se o formulário estiver indisponível, abra uma issue solicitando um contato privado, sem publicar detalhes técnicos da falha.

Informe a versão do TR Tweaks, a edição do Windows, as permissões usadas, o efeito observado e o resultado esperado. Descreva passos mínimos com arquivos descartáveis. Oculte nomes, caminhos, endereços de rede e informações de contas. Não envie históricos completos, exportações do Registro ou credenciais.

As correções são destinadas à [versão estável mais recente](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/latest). Ao relatar um problema de versão anterior, indique também se ele ocorre na estável atual, quando for seguro verificar.

## Download e atualização

A **2.7.3 estável portátil** está disponível para [download direto em Windows x64](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/TRTweaks-2.7.3-x64.exe). O aplicativo funciona sem instalação e não tem assinatura digital nem atualização automática.

1. Baixe o executável e o [manifesto SHA-512](https://github.com/Thiago-Roqu3/TR-Tweaks/releases/download/v2.7.3/SHA512.txt).
2. Antes de abrir o aplicativo, compare `Get-FileHash .\TRTweaks-2.7.3-x64.exe -Algorithm SHA512` com a linha `TRTweaks-2.7.3-x64.exe` no manifesto. O executável avulso é idêntico ao que acompanha a documentação no ZIP opcional.
3. Interrompa o uso se houver divergência. O manifesto não possui assinatura. Ele permite comparar os arquivos, mas não autentica o publicador.

Para gerar o pacote portátil, execute `.\package-release.ps1 -Portable` em uma revisão limpa. Publique o executável com o número de versão no nome, para que clientes antigos não o instalem automaticamente. Inclua o manifesto e o pacote com a documentação e as licenças. A opção `-Preview` é reservada aos testes do CI.

## Canal separado de distribuição assinada

Para distribuir uma versão com instalação e atualização automáticas, use uma árvore Git limpa, conta de publicação protegida e certificado de assinatura de código confiável em CurrentUser\My, com chave privada protegida. Execute no PowerShell do Windows com o SDK instalado.

~~~powershell
.\package-release.ps1 -Thumbprint $cert.Thumbprint
~~~

O script incorpora a impressão SHA-256, compila, assina o EXE, valida a assinatura e o carimbo, verifica a lista completa de arquivos do ZIP e seus hashes e assina o manifesto. Publique juntos o EXE, ZIP, SHA512.txt e SHA512.p7s da mesma pasta de dist. BUILD.txt registra a revisão e o canal. Não publique a prévia do CI como versão oficial.

Para rotacionar, inclua -NextSigner com os 64 dígitos hexadecimais do SHA-256 do certificado seguinte em uma versão de transição assinada pelo certificado atual. Distribua essa versão antes da troca. Clientes que pularem a transição precisarão instalar manualmente. Em caso de comprometimento, revogue o certificado, suspenda a publicação e redistribua o build com a nova identidade por um canal confiável.

## Atualizações automáticas do canal assinado

Somente a edição configurada para o canal assinado verifica e instala atualizações ao abrir. O cliente exige `SHA512.p7s`, uma assinatura CMS destacada que cobre o cabeçalho ASCII “TRTweaks Windows x64 X.Y.Z” seguido de LF e os bytes exatos de `SHA512.txt`. Ele confere a assinatura SHA-256, a validade do certificado e a impressão do signatário incorporada ao programa. O atualizador consulta a versão estável via HTTPS e valida os metadados do arquivo, o tamanho até 32 MiB, o cabeçalho PE x64, o SHA-256 do GitHub para o manifesto e o executável e o SHA-512 do executável listado em `SHA512.txt`. Manifestos ausentes, entradas duplicadas ou tamanhos divergentes interrompem a atualização. A troca automática exige o repositório oficial configurado na compilação e execução sem elevação. O aplicativo guarda um `.bak` na pasta do executável e não inicia o download como processo.

Se a troca falhar, confira o aviso em Ajustes. Para recuperar a versão anterior, encerre todas as instâncias, preserve o arquivo atual e restaure a cópia `.bak` com o nome do executável. Confira o hash da versão correspondente antes de abrir.

## Privilégios e recuperação

Use a interface sem elevação. O processo administrativo executa um único pedido tipado, exige confirmação e termina. A conta confirmada no UAC deve coincidir com a conta de origem para manter os backups no perfil correto. O modo elevado manual exige consentimento adicional. As alterações de conta registram progresso em preferences-pending.json. Uma etapa pendente pode ter sido interrompida entre a escrita e a verificação. Releia os valores antes de repetir a operação. Preserve os backups.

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

## GPU e bibliotecas

O leitor MAHM abre a memória compartilhada somente para leitura. As métricas são informativas e não autorizam alterações de hardware. A biblioteca ADLX é carregada a partir do System32. O código de integração usa os [bindings Rust oficiais AMD ADLX v2.0](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX/tree/1ca2dd42f1df8cbd045489b7a20013a07692a446/Samples/rust/amd-adlx), incluídos em vendor/amd-adlx com a licença MIT. A cópia local fixa Rust 2021 e limita a busca da DLL ao diretório de sistema. Os drivers e aplicativos dos fabricantes não são redistribuídos.

A prévia foi verificada em uma GeForce. O caminho de ajuste AMD ainda precisa de validação em hardware dedicado compatível. Use apenas com consentimento do proprietário e com os perfis preservados. O TR Tweaks não define tensões, frequências ou curvas de ventilação manuais. Os sensores não constituem um mecanismo de desligamento ou garantia de estabilidade.
