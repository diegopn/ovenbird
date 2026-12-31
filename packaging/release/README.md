# Publicação pela main

Cada push na `main` inicia **Publish Ovenbird**. Um merge gera esse push.
O fluxo executa os testes e compila os pacotes para as arquiteturas existentes.
Se alguma etapa de validação ou compilação obrigatória falhar, a release não é publicada.

O fluxo assina os RPMs e os índices APT e RPM, publica a release no GitHub e
envia os repositórios ao GitHub Pages. Depois publica os Snaps no canal stable,
notifica o FlatPark, propõe a atualização da ficha e envia o MSIX para a Microsoft Store quando todas as
configurações da Microsoft Store estiverem cadastradas. Sem elas, o fluxo avisa e pula
a Microsoft Store. Sem o token do catálogo FlatPark, a notificação da versão continua,
mas a proposta de ficha é pulada. As lojas podem levar tempo
para revisar ou disponibilizar uma atualização.

## Configuração inicial

Em **Settings > Pages**, selecione **GitHub Actions** como origem. O endereço
usado pelos pacotes é `https://diegopn.github.io/ovenbird/`. Se o repositório
mudar de nome ou proprietário, atualize os endereços em `stamp.py` e habilite
Pages no novo endereço. O token do workflow precisa poder criar releases e
tags. Regras de proteção podem exigir uma configuração adicional.

Em **Settings > Secrets and variables > Actions**, configure os secrets abaixo.
Os dados de assinatura e Snap são obrigatórios. A Microsoft Store e a ficha do FlatPark são publicadas quando suas configurações estão disponíveis.

| Secret | Conteúdo |
| --- | --- |
| `LINUX_REPOSITORY_SIGNING_KEY` | Chave privada OpenPGP de assinatura, exportada em formato ASCII, sem senha para uso no CI |
| `SNAPCRAFT_STORE_CREDENTIALS` | Credenciais de publicação do snap `ovenbird` |
| `AZURE_AD_TENANT_ID` | ID do tenant do Partner Center |
| `AZURE_AD_APPLICATION_CLIENT_ID` | ID da aplicação autorizada no Partner Center |
| `AZURE_AD_APPLICATION_SECRET` | Segredo da aplicação |
| `FLATPARK_CATALOG_TOKEN` | Token dedicado para abrir e atualizar a proposta no fork do FlatPark |

Crie uma chave RSA de assinatura dedicada ao repositório. Guarde uma cópia
segura fora do CI. Exporte a chave privada diretamente para o secret, sem
imprimi-la no terminal. Trocar a chave exige planejar a atualização das
instalações que ainda confiam na chave anterior.

```sh
gpg --armor --export-secret-keys FINGERPRINT | gh secret set LINUX_REPOSITORY_SIGNING_KEY
```

Para restringir as credenciais do Snap, consulte a
[documentação de autenticação](https://snapcraft.io/docs/snapcraft-authentication/).
Autorize a publicação do `ovenbird` no canal stable.

Crie também estas variáveis de repositório.

| Variável | Conteúdo |
| --- | --- |
| `MSSTORE_PRODUCT_ID` | ID do produto no Partner Center |
| `MSSTORE_PACKAGE_IDENTITY` | Package identity name |
| `MSSTORE_PUBLISHER` | Publisher completo, incluindo `CN=` |
| `MSSTORE_PUBLISHER_DISPLAY` | Publisher display name |

O FlatPark usa os DEBs da release para manter seus próprios pacotes Flatpak.
O workflow envia a notificação após publicar a release, sem gerar Flatpaks neste
repositório. O aplicativo precisa estar cadastrado no catálogo do FlatPark.

A conta e a ficha do aplicativo precisam existir no Partner Center. O aplicativo
gratuito precisa estar publicado na Store. Autorize a aplicação do tenant com
a função Manager para enviar atualizações. O envio usa a API de submissão
e inclui a ficha e as capturas nos cinco idiomas. A
[documentação da Microsoft](https://learn.microsoft.com/windows/apps/publish/msstore-dev-cli/github-actions)
descreve os requisitos.

## Versões e recuperação

O fluxo usa a versão completa de `Cargo.toml`. Para publicar uma versão nova,
atualize o arquivo junto com `Cargo.lock`, `meson.build` e o AppStream. Merges
que mantêm a versão já publicada executam as verificações sem criar outra release.
O MSIX usa `1.8.5.0` para a versão `0.8.5`, pois a Store reserva o quarto
componente e exige um major diferente de zero. O fluxo recusa versões fora dos
limites do MSIX ou anteriores à última release.

Se já houver um MSIX publicado, confira se a primeira versão gerada supera
a versão existente no Partner Center.

Em caso de falha parcial, execute novamente apenas o job necessário na execução
original. Para atualizar só a ficha da Snap Store, execute **Publish existing release
to Snap Store** com a tag atual e `metadata_only` ativado. Para reconstruir os
MSIX de uma tag existente, use **Windows packages** com a tag, a versão e a
identidade do Partner Center. Essas ações não criam uma release no GitHub.
O fluxo impede que uma release antiga substitua a atual.
Verifique a certificação no Partner Center e os resultados do envio ao
FlatPark quando uma loja rejeitar um pacote. Credenciais expiradas precisam
ser renovadas.

Os pacotes DEB e RPM publicados na release adicionam a origem assinada do
Ovenbird. Usuários que instalaram pacotes antigos sem essa origem precisam
instalar um pacote novo uma vez. A instalação automática de atualizações
depende das preferências do sistema.
