# Metadados de distribuição

A fonte de verdade é [ovenbird.json](ovenbird.json). Ela reúne nome, resumo, descrição, licença, links, categorias e referências aos ícones e às capturas. Os IDs técnicos de aplicativo e executável devem permanecer estáveis para preservar instalações existentes.

## Atualização

1. Edite `packaging/metadata/ovenbird.json`.
2. Se alterar uma imagem, atualize o arquivo em `data/`, a URL imutável da captura quando aplicável e o SHA-256 correspondente em `asset_sha256`. As URLs das capturas precisam apontar para os mesmos bytes versionados. Para atualizar o ícone Windows, execute `python3 packaging/metadata/icons.py ico data/branding/ovenbird.ico` antes de atualizar seu SHA-256.
3. Execute `python3 packaging/metadata/sync.py write`.
4. Execute `python3 packaging/metadata/sync.py check` e `python3 -m unittest discover -s packaging/metadata/tests -v`.
5. Revise e faça commit dos arquivos gerados junto com a fonte.

O CI verifica a sincronização. Snap e RPM recebem seus campos próprios. DEB, Windows e macOS consultam a mesma fonte durante o empacotamento. Flatpak e AppImage usam o AppStream, o arquivo desktop e os ícones instalados pelo Meson. As diferenças de categoria entre plataformas usam os valores apropriados de cada uma.

## Catálogos externos

O FlatPark mantém uma cópia dos metadados na pasta do pacote. Para comparar ou atualizar uma cópia local, execute respectivamente

```sh
python3 packaging/metadata/sync.py check --flatpark-dir /caminho/registry/io.github.diegopn.ovenbird
python3 packaging/metadata/sync.py write --flatpark-dir /caminho/registry/io.github.diegopn.ovenbird
```

O script preserva o endereço do rastreador de problemas do empacotamento no FlatPark. A alteração na cópia precisa ser enviada ao repositório da solicitação correspondente.

O cartão do FlatPark mostra a primeira frase da descrição AppStream. A seta
abre o texto completo. Por isso, a primeira frase deve apresentar os recursos
principais do Ovenbird. A nota específica do pacote FlatPark fica em
`flatpark_note` e entra apenas na cópia do catálogo.

Após atualizar os metadados, confira o diff da cópia e envie a alteração ao
repositório `flatpark/flatpark` em um PR separado. A notificação de uma release
atualiza os arquivos do pacote e não garante a atualização da descrição.

A categoria, as imagens e o banner do painel Snap Store são gerenciados no próprio painel. O banner está em `data/branding/ovenbird-snap-banner.png`. Quando esses dados mudarem, atualize também o painel e confira a ficha pública. O comentário no YAML registra a categoria escolhida, pois o Snapcraft não aceita uma categoria de loja nesse campo.

## Ícones nativos

Os arquivos PNG em `data/icons/` e o SVG em `data/` são verificados por checksum. O ícone Windows é incorporado ao executável e ao instalador. O empacotamento macOS gera o ícone do aplicativo usando `sips` e `iconutil`.
