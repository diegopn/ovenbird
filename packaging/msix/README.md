# Microsoft Store

O workflow [Windows packages](../../.github/workflows/windows.yml) prepara pacotes MSIX x64 e ARM64 a partir do mesmo aplicativo usado nos instaladores Windows. O pacote para a Store é gerado sem assinatura. A Microsoft assina o MSIX depois da certificação.

Após o cadastro inicial, [Publish Ovenbird](../release/README.md) pode reunir as
arquiteturas e enviar a atualização ao Partner Center a cada push na `main`.

## Cadastro e identidade

1. Entre em https://storedeveloper.microsoft.com/ com a conta Microsoft responsável pela publicação. Escolha o tipo de conta adequado e conclua a verificação solicitada.
2. No Partner Center, reserve o nome Ovenbird, se estiver disponível. Copie os valores de identidade do pacote, publisher e nome de exibição do publisher.
3. Execute o workflow Windows packages por §workflow_dispatch§, preenchendo §store_identity§, §store_publisher§, §store_publisher_display§ e §store_display_name§ com os valores do Partner Center. Os campos são públicos na execução. Nunca informe senha ou certificado.
4. Baixe os artefatos §ovenbird-msix-store-x86_64§ e §ovenbird-msix-store-arm64§. Execuções sem identidade geram apenas pacotes de teste, identificados como §test§.
5. Envie os MSIX na seção Packages do envio no Partner Center. Confira se as identidades e versões correspondem à página Product identity.

O fluxo manual permite preparar a primeira publicação no portal. A API exige
uma primeira submissão concluída no Partner Center, incluindo a classificação
etária. Cadastre os dados de suporte, privacidade, mercados e preço no portal.
As atualizações posteriores usam as credenciais e variáveis descritas em
[Publicação pela main](../release/README.md).

## Publicação automática da ficha

`publish.py` envia o bundle x64 e ARM64 e as fichas em inglês, português do
Brasil, espanhol da Espanha, francês da França e italiano. Os textos, termos de
busca e legendas vêm de [ovenbird.json](../metadata/ovenbird.json). As quatro
capturas de `data/screenshots/store/` são usadas em cada idioma, na ordem do
arquivo de metadados. O nome Ovenbird precisa estar reservado para o produto.

O script usa a [API oficial de submissão](https://learn.microsoft.com/windows/uwp/monetize/manage-app-submissions).
Ele confere a identidade do bundle e do produto, as duas arquiteturas, a versão
publicada e os arquivos das capturas antes de criar um rascunho. Preserva preço e
disponibilidade. Substitui os pacotes e as capturas dos cinco idiomas, com
publicação imediata após a certificação. A política de privacidade e os contatos são mantidos
nas propriedades do produto no portal, pois a API não altera esses campos.

No job da Store, faça checkout do mesmo commit da release antes de executar o
passo abaixo. Ele pressupõe que a etapa anterior criou `Ovenbird.msixbundle` em
`RUNNER_TEMP` e que `plan` forneceu `store_version`.

~~~yaml
- uses: actions/checkout@v7
  with:
    persist-credentials: false
- name: Publish bundle and listings
  shell: pwsh
  env:
    TENANT: ${{ secrets.AZURE_AD_TENANT_ID }}
    CLIENT: ${{ secrets.AZURE_AD_APPLICATION_CLIENT_ID }}
    CLIENT_SECRET: ${{ secrets.AZURE_AD_APPLICATION_SECRET }}
    PRODUCT: ${{ vars.MSSTORE_PRODUCT_ID }}
    STORE_VERSION: ${{ needs.plan.outputs.store_version }}
  run: |
    python packaging/msix/publish.py --bundle "$env:RUNNER_TEMP/Ovenbird.msixbundle" --version "$env:STORE_VERSION" --publish
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
~~~

A aplicação do Microsoft Entra deve estar associada à conta do Partner Center
com a função Manager. O ID do vendedor não é usado pela API de MSIX. Guarde o
segredo somente nos secrets do repositório. O script não imprime tokens nem o
endereço de upload.

Sem `--publish`, o comando apenas valida os arquivos locais. Com `--publish`,
ele cria e confirma uma submissão real. Uma submissão pendente ou uma versão
igual ou superior na Store interrompe o envio. Se houver falha após a criação
do rascunho, confira o ID registrado no log antes de repetir. Resolva o rascunho
existente pela API ou remova-o após confirmar que pode descartá-lo. Evite editar
no portal um rascunho criado pela API, pois isso pode impedir sua confirmação.
O sucesso indica que a Store aceitou a confirmação para processamento. A
certificação e a publicação ainda podem falhar depois disso.

## Antes do envio

- Instale e teste o pacote em Windows x64 e ARM64, inclusive abertura e gravação de projetos, importação e exportação BibTeX, criação por modelos e prévia de PDF. A compilação requer um compilador LaTeX instalado separadamente.
- Confira a ficha em [listing.md](listing.md), as imagens e a política de privacidade. A URL da política é https://diegopn.github.io/ovenbird-site/privacy/ depois da publicação do site.
- Envie as quatro [capturas oficiais](../../data/screenshots/store/) na ordem de [listing.md](listing.md). O artefato `store-listing` do workflow de qualidade reúne as mesmas imagens e os textos de todos os idiomas.
- Revise os avisos de licença e assegure a disponibilidade do código-fonte correspondente às bibliotecas distribuídas. O pacote inclui os avisos disponíveis no MSYS2 e um inventário das versões do ambiente de build. Preserve os fontes e patches correspondentes ao distribuir versões definitivas.
- Preencha a classificação etária, os mercados, o preço e as informações de suporte. Revise o contrato da Store antes de aceitar e enviar para certificação.

Para testar fora da Store, um pacote local precisa de assinatura e confiança do certificado na máquina de teste. Use um certificado de desenvolvimento próprio. Para distribuição direta confiável, a assinatura Authenticode exige um certificado apropriado. O fluxo da Store não exige comprar um certificado.

## Verificações locais

Os testes do gerador não exigem Windows.

~~~sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s packaging/msix/tests -v
~~~

Para validar um bundle sem acessar a Store, informe a versão gravada nele.

~~~sh
python3 packaging/msix/publish.py --bundle Ovenbird.msixbundle --version 1.8.42.0
~~~

O empacotamento usa MakeAppx do Windows SDK no runner Windows. O manifesto
recebe o major de `Cargo.toml` acrescido de um. O quarto componente fica em zero.

## Referências

- https://learn.microsoft.com/windows/apps/publish/store-readiness-checklist
- https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/app-package-requirements
- https://learn.microsoft.com/windows/apps/publish/whats-new-individual-developer
- https://learn.microsoft.com/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services
- https://learn.microsoft.com/windows/uwp/monetize/update-an-app-submission
- https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/screenshots-and-images
