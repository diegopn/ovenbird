# Pacotes para Windows e macOS

Os workflows Windows packages e macOS Apple Silicon packages executam em pushes para `main`, em pull requests para `develop` e `main` e por execução manual.

Os artefatos ficam disponíveis na execução do GitHub Actions por 30 dias.

- Windows x64 gera um instalador por usuário (`setup.exe`) e um ZIP portátil com o executável, as bibliotecas GTK e os recursos.
- macOS ARM64 gera um DMG e um ZIP com o aplicativo `.app`. O pacote inclui as bibliotecas necessárias e recebe assinatura ad hoc.

Os pacotes usam Rust 1.92.0 e as dependências GTK fornecidas por MSYS2 e Homebrew. O build utiliza o cache Cargo do repositório e baixa as dependências adicionais específicas da plataforma antes da compilação offline.

O aplicativo precisa de uma distribuição LaTeX instalada separadamente para compilar documentos. A assinatura ad hoc do macOS pode exigir autorização manual no primeiro acesso. A assinatura com certificado Apple Developer, notarização e assinatura Authenticode do Windows exigem credenciais próprias e ainda não estão configuradas.
