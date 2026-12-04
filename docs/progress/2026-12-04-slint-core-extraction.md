# F22.03 — sincronização da extração do core

## Alterações

- Sincronização local do PR #73 com o head `eb71ec1836297938779a12a8139b52a17cc3ec28` do PR #15, baseado em `main` `d3101f6bca525b651eb9c08b0084a3d9f9995f93`, por merge normal.
- Os 33 módulos Rust portáveis em `backend/core/src` têm os mesmos blobs que `backend/src` no `main` atual. As seis cópias de módulos introduzidas na raiz pelo parent eram idênticas às cópias do core e foram removidas da raiz.
- O manifesto do core exclui `once_cell`, `regex`, `tokio` e `xz2`; o pacote desktop mantém as dependências ainda usadas por `bridge`, `stats` e `main`. `regex` também foi removida do manifesto desktop por não ter consumidor no código Rust. Cargo atualizou o lockfile.
- O fork local `spin_on` trocou a API obsoleta `spin_loop_hint` por `core::hint::spin_loop`; os testes e Clippy do preview repetidos depois da correção não emitiram avisos.

## Validação local

- `cargo +1.100.0 fmt --manifest-path backend/Cargo.toml --all -- --check` e os equivalentes para `backend/core/Cargo.toml` e `experiments/slint-preview/Cargo.toml` passaram.
- `cargo metadata --locked --format-version 1` passou: backend 486 pacotes, core 81, preview 555.
- Core: 275 testes unitários e 2 headless passaram; Clippy com `-D warnings` passou.
- Backend/Tauri: 275 testes core e 9 testes Tauri passaram; Clippy com `-D warnings` passou.
- Preview Slint: 42 testes passaram; Clippy com `-D warnings` passou após a correção de `spin_loop_hint`.
- Os 11 testes House Rules, `scripts/check_house_rules.py` e `git diff --check` passaram.
- A fixture shell do guard de source não foi executada localmente; o ambiente Windows não tem Bash/JQ funcionais. O CI exact-head do #73 ainda precisa validar essa fixture em Windows/Linux.

## CI exact-head e aceitação pendente

No código #73 `4d4c32a81af2c8f405a64ba3af20b96a7f2cb760`, todas as runs terminaram com sucesso:

- [CI 47379917678](https://github.com/croquete1/obdium/actions/runs/47379917678): formatação, sintaxe JavaScript e testes/Clippy/build release em Windows/Linux.
- [Core probe 47379917664](https://github.com/croquete1/obdium/actions/runs/47379917664): formato, testes/Clippy/build release em Windows/Linux.
- [Slint preview 47379917874](https://github.com/croquete1/obdium/actions/runs/47379917874): formato, testes/Clippy/build release; smoke AT-SPI/teclado e X11 em Linux, smoke de janela nativa em Windows.
- [House Rules 47379917679](https://github.com/croquete1/obdium/actions/runs/47379917679), [Rust format 47379917657](https://github.com/croquete1/obdium/actions/runs/47379917657) e [dependency refresh 47379917902](https://github.com/croquete1/obdium/actions/runs/47379917902).

No parent #15 `eb71ec1`, CI 47373806719, Slint preview 47373806142, House Rules 47373806152, Rust format 47373806189 e main push evidence 47373806070 passaram. A última auditoria estrita registada no lock do #15 identificou cinco avisos RustSec `unmaintained`; não foram suprimidos e não se repetiu a auditoria estrita após a sincronização do #73.

O #73 permanece draft e não tem review formal. Acessibilidade completa, Wayland, paridade visual/funcional, sessão real, migração SQLite/histórico, upgrade/rollback e packaging continuam por validar. F22.03 permanece parcial; não houve merge para `main` nem cutover. Tauri permanece operacional.

## Armazenamento

Os testes usaram `backend/target` partilhado; não foi criado `experiments/slint-preview/target`. O target ativo cresceu de 9.237.029.835 para 9.743.664.298 bytes e `backend/core/target` de 745.691.071 para 781.880.283 bytes. O C: tinha 93.932.945.408 bytes livres na medição após testes. Os targets foram mantidos por serem caches ativos. `scripts/__pycache__` pré-existente foi preservado; não houve limpeza destrutiva.
