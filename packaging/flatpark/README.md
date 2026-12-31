# Atualização da ficha do FlatPark

A release publicada avisa o FlatPark pela ação oficial. O FlatPark atualiza os
arquivos de instalação e o histórico de versões. A ficha e as capturas ficam em
uma cópia separada no repositório `flatpark/flatpark`.

Quando o fluxo de publicação termina, o fluxo do FlatPark verifica se o commit
publicou a versão estável mais recente. Se houver diferenças na ficha, ele usa
`packaging/metadata/sync.py` para gerar uma proposta no fork `diegopn/flatpark`.
As imagens apontam para o SHA da release. A proposta altera apenas
`flatpark.yml` e o AppStream do Ovenbird e abre ou atualiza um PR no upstream.
O fluxo não faz merge nem força atualizações da branch.

## Configuração

Crie o secret `FLATPARK_CATALOG_TOKEN` no repositório Ovenbird. Use um token
dedicado da conta `diegopn`, com acesso de escrita ao fork e permissão para abrir
PRs no repositório público `flatpark/flatpark`. Um token clássico com escopo
`public_repo` atende a essas operações, mas concede acesso a outros repositórios
públicos da conta. Defina uma expiração e renove o token quando necessário.
Um token de escopo mais restrito também serve se permitir as duas operações.

Para repetir a sincronização, execute **Publish FlatPark updates** pela aba
Actions em `main`, informando a tag estável mais recente. O fluxo para se a
branch `ovenbird-catalog-sync` tiver alterações que não reconhece. Revise a
branch e o PR antes de retomar a execução.
