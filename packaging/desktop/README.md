# Pacotes para Windows

O workflow Windows packages executa em pushes para `develop`, em pull requests
e pela publicação da `main`. Ele gera instaladores e arquivos ZIP para x64 e
ARM64. Os artefatos de cada execução ficam disponíveis por 30 dias.

O build usa Rust 1.92.0 e as dependências GTK do MSYS2. O aplicativo precisa de
uma distribuição LaTeX instalada separadamente para compilar documentos.
A assinatura Authenticode para distribuição direta exige credenciais próprias.
