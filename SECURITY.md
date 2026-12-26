# Segurança

## Relatar uma vulnerabilidade

Use o [canal privado de segurança](https://github.com/Thiago-Roqu3/CacheVoid/security/advisories/new). Informe a versão, a edição do Windows, o comportamento observado e como reproduzir o problema em uma pasta descartável. Se o canal estiver indisponível, abra uma issue solicitando um contato privado, sem detalhes sensíveis.

Remova nomes de usuário, caminhos pessoais, endereços de rede e conteúdo de documentos. Não envie seu histórico completo ou uma exportação do Registro. Não reproduza uma falha de exclusão com dados reais.

## Uso do aplicativo

- Baixe os binários pela página de releases deste repositório. Compare a soma SHA-256 antes de executar.
- Use privilégios normais para análise e limpeza. Revise caminhos, principalmente ao usar **Selecionar tudo**.
- O aplicativo verifica novamente os arquivos antes da remoção. Mudanças concorrentes ou falta de permissão podem causar falhas parciais.
- As preferências e os backups ficam no perfil local. Mantenha cópias independentes de arquivos importantes.
- O atualizador opcional confere o resumo SHA-256 retornado pela API de releases e salva o download para substituição manual. Ele não executa a atualização automaticamente.
