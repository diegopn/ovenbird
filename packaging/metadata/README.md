# Metadados de distribuição

A fonte de verdade é [ovenbird.json](ovenbird.json). Ela reúne o nome Ovenbird, o resumo, a descrição, os termos de busca, a licença, os links e as capturas. As fichas usam o mesmo conteúdo em inglês, português do Brasil, espanhol, francês e italiano. Os IDs técnicos permanecem estáveis para preservar as instalações existentes.

As quatro imagens em `data/screenshots/store/` são as capturas oficiais. Use os mesmos arquivos e a mesma ordem em todas as lojas. As legendas são traduzidas quando a loja oferece esse campo. As capturas mostram o aplicativo em inglês para manter o material visual idêntico entre versões e idiomas.

## Atualização

1. Edite `packaging/metadata/ovenbird.json`.
2. Ao trocar uma imagem, atualize o arquivo, suas dimensões, a URL e o SHA-256 em `asset_sha256`. Para gerar o ícone Windows, execute `python3 packaging/metadata/icons.py ico data/branding/ovenbird.ico` antes de atualizar o checksum.
3. Execute `python3 packaging/metadata/sync.py write`.
4. Execute as verificações abaixo.

~~~sh
python3 packaging/metadata/sync.py check
python3 -B -m unittest discover -s packaging/metadata/tests -v
python3 -B -m unittest discover -s packaging/release/tests -v
python3 -B -m unittest discover -s packaging/msix/tests -v
~~~

Revise e inclua os arquivos gerados e as imagens no mesmo commit. O CI verifica a sincronização e disponibiliza o artefato `store-listing` com textos, ícones e capturas. Também é possível gerar o ZIP localmente.

~~~sh
python3 packaging/metadata/sync.py export-store --output /caminho/ovenbird-store-listing.zip
~~~

O ZIP contém a ficha da Microsoft Store em cinco idiomas, os textos do Snap e as imagens oficiais. O AppStream, o arquivo desktop, o Snap e o RPM recebem seus campos próprios. DEB e Windows consultam a mesma fonte durante o empacotamento. As categorias seguem os nomes aceitos em cada plataforma.

## FlatPark

O FlatPark mantém uma cópia dos metadados na pasta do pacote. Depois que as imagens forem enviadas ao GitHub, use o SHA completo do commit para apontar as capturas a arquivos imutáveis.

~~~sh
python3 packaging/metadata/sync.py write --flatpark-dir /caminho/registry/io.github.diegopn.ovenbird --revision SHA_DE_40_CARACTERES
python3 packaging/metadata/sync.py check --flatpark-dir /caminho/registry/io.github.diegopn.ovenbird --revision SHA_DE_40_CARACTERES
~~~

O script preserva o rastreador de problemas do empacotamento. O fluxo de publicação abre ou atualiza um PR no catálogo a partir do fork configurado. A aprovação depende dos mantenedores. Consulte [FlatPark](../flatpark/README.md). Na release do Ovenbird, o processo de empacotamento também fixa as URLs do AppStream no commit usado para a compilação.

## Snap Store

O fluxo de publicação envia o resumo, a descrição e o ícone do pacote amd64.
A atualização para se houver conflito com uma edição no painel. As capturas
oficiais são enviadas pelo fluxo de metadados do Snap. A categoria e o banner
continuam gerenciados no painel. O banner está em
`data/branding/ovenbird-snap-banner.png`. O comentário no YAML registra a
categoria escolhida.

## Microsoft Store

O fluxo da Microsoft Store envia os campos de [listing.md](../msix/listing.md) e as quatro imagens nos cinco idiomas. A primeira submissão precisa ser concluída no Partner Center. Consulte [Microsoft Store](../msix/README.md) para os requisitos e a recuperação de falhas.

## Ícones nativos

Os arquivos PNG em `data/icons/` e o SVG em `data/` são verificados por checksum. O ícone Windows é incorporado ao executável e ao instalador.
