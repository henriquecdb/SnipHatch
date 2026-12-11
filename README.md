# SnipHatch

Gerenciador de snippets de código para Windows, com interface em Rust e biblioteca local.

## Instalar no Windows 11

Baixe o [instalador do SnipHatch](https://github.com/henriquecdb/SnipHatch/releases/latest/download/SnipHatch-Setup-x64.exe), execute-o e abra **SnipHatch** pelo menu Iniciar. O instalador funciona por usuário, sem privilégios de administrador, e o aplicativo já vem compilado. Rust, Cargo e Visual Studio são necessários apenas para quem compila o projeto.

O desinstalador pode ser aberto em **Configurações > Aplicativos > Aplicativos instalados**. A biblioteca local é preservada na desinstalação.

## Compilar no Windows

Use Rust com o toolchain MSVC e as ferramentas de compilação C++ do Visual Studio.

```powershell
cargo run --locked
cargo build --release --locked
```

O executável fica em `target/release/sniphatch.exe`. A biblioteca SQLite fica em `%LOCALAPPDATA%\SnipHatch\library.sqlite3`.

### Gerar o instalador

Com o toolchain `x86_64-pc-windows-msvc` e o [Inno Setup 6](https://jrsoftware.org/isdl.php) instalados, execute:

```powershell
.\installer\build.ps1
```

Use `-InnoCompiler` se precisar indicar o caminho do `ISCC.exe`. O instalador é gerado em `target/installer/SnipHatch-Setup-x64.exe`.

## Usar

- Crie um snippet, adicione tags separadas por vírgulas e salve com **Ctrl+S**.
- A linguagem é detectada pelo conteúdo enquanto você digita. Digite um nome ou extensão no campo de linguagem para escolher manualmente, ou limpe o campo para voltar à detecção automática.
- No editor, **Enter** acompanha a indentação e abre espaço dentro de pares. Use **Tab** para indentar e **Shift+Tab** para recuar. Parênteses, colchetes, chaves e aspas duplas são completados durante a digitação.
- Busque pelo título, código, tags ou linguagem. Use **Favoritos** para filtrar a lista.
- Com o SnipHatch aberto, pressione **Ctrl+Shift+Espaço** de outro aplicativo. Use as setas para escolher o snippet, **Enter** para copiar e **Esc** para sair da busca rápida.
- Escreva campos como `{{projeto}}` e `{{porta}}` no trecho. Ao copiar, preencha os valores solicitados.
- Use **Exportar** para fazer uma cópia em JSON. **Importar** adiciona os snippets de um JSON exportado pelo SnipHatch à biblioteca atual.

## Licença

MIT.
