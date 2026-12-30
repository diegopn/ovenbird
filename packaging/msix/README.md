# Microsoft Store

O workflow [Windows packages](../../.github/workflows/windows.yml) prepara pacotes MSIX x64 e ARM64 a partir do mesmo aplicativo usado nos instaladores Windows. O pacote para a Store é gerado sem assinatura. A Microsoft assina o MSIX depois da certificação.

Após o cadastro inicial, [Publish Ovenbird](../release/README.md) reúne as
arquiteturas e envia a atualização ao Partner Center a cada push na `main`.

## Cadastro e identidade

1. Entre em https://storedeveloper.microsoft.com/ com a conta Microsoft responsável pela publicação. Escolha o tipo de conta adequado e conclua a verificação solicitada.
2. No Partner Center, reserve o nome Ovenbird, se estiver disponível. Copie os valores de identidade do pacote, publisher e nome de exibição do publisher.
3. Execute o workflow Windows packages por §workflow_dispatch§, preenchendo §store_identity§, §store_publisher§, §store_publisher_display§ e §store_display_name§ com os valores do Partner Center. Os campos são públicos na execução. Nunca informe senha ou certificado.
4. Baixe os artefatos §ovenbird-msix-store-x86_64§ e §ovenbird-msix-store-arm64§. Execuções sem identidade geram apenas pacotes de teste, identificados como §test§.
5. Envie os MSIX na seção Packages do envio no Partner Center. Confira se as identidades e versões correspondem à página Product identity.

O fluxo manual permite preparar a primeira publicação no portal. As atualizações
posteriores usam as credenciais e variáveis descritas em [Publicação pela main](../release/README.md).

## Antes do envio

- Instale e teste o pacote em Windows x64 e ARM64, inclusive abertura e gravação de projetos, importação e exportação BibTeX, criação por modelos e prévia de PDF. A compilação requer um compilador LaTeX instalado separadamente.
- Confira a ficha em [listing.md](listing.md), as imagens e a política de privacidade. A URL da política é https://diegopn.github.io/ovenbird-site/privacy/ depois da publicação do site.
- A Store exige pelo menos uma captura de tela. O workflow tenta capturar a janela real durante o teste e disponibiliza um artefato quando há uma tela com resolução suficiente. Revise a imagem antes de enviá-la. Se a captura não estiver disponível, use uma instalação Windows e uma tela de pelo menos 1366 × 768.
- Revise os avisos de licença e assegure a disponibilidade do código-fonte correspondente às bibliotecas distribuídas. O pacote inclui os avisos disponíveis no MSYS2 e um inventário das versões do ambiente de build. Preserve os fontes e patches correspondentes ao distribuir versões definitivas.
- Preencha a classificação etária, os mercados, o preço e as informações de suporte. Revise o contrato da Store antes de aceitar e enviar para certificação.

Para testar fora da Store, um pacote local precisa de assinatura e confiança do certificado na máquina de teste. Use um certificado de desenvolvimento próprio. Para distribuição direta confiável, a assinatura Authenticode exige um certificado apropriado. O fluxo da Store não exige comprar um certificado.

## Verificações locais

Os testes do gerador não exigem Windows.

~~~sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s packaging/msix/tests -v
~~~

O empacotamento usa MakeAppx do Windows SDK no runner Windows. O manifesto
recebe o major de `Cargo.toml` acrescido de um. O quarto componente fica em zero.

## Referências

- https://learn.microsoft.com/windows/apps/publish/store-readiness-checklist
- https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/app-package-requirements
- https://learn.microsoft.com/windows/apps/publish/whats-new-individual-developer
