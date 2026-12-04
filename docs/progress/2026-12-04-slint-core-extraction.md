# F22.03 — sincronização da extração do core

## Alterações

- Sincronização local do PR #73 com o head `eb71ec1836297938779a12a8139b52a17cc3ec28` do PR #15, baseado em `main` `d3101f6bca525b651eb9c08b0084a3d9f9995f93`, por merge normal.
- Os 33 módulos Rust portáveis em `backend/core/src` têm os mesmos blobs que `backend/src` no `main` atual. As seis cópias de módulos introduzidas na raiz pelo parent eram idênticas às cópias do core e foram removidas da raiz.
- O manifesto do core exclui `once_cell`, `regex`, `tokio` e `xz2`; o pacote desktop mantém as dependências ainda usadas por `bridge`, `stats` e `main`. `regex` também foi removida do manifesto desktop por não ter consumidor no código Rust. Cargo atualizou o lockfile.
- O fork local `spin_on` trocou a API obsoleta `spin_loop_hint` por `core::hint::spin_loop`; os testes e Clippy do preview repetidos depois da correção não emitiram avisos.

## Validação local

- `cargo +1.100.0 fmt --manifest-path backend/Cargo.toml --all -- --check` e os equivalentes para `backend/core/Cargo.toml` e `experiments/slint-preview/Cargo.toml` passaram.
- `cargo metadata --locked --format-version 1` passou: backend 486 pacotes, core 81, preview 555.
- Core: 280 testes unitários e 2 headless passaram; Clippy com `-D warnings` passou.
- Backend/Tauri: 280 testes core e 9 testes Tauri passaram; Clippy com `-D warnings` passou.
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

## Smoke nativo Windows após o head `daece133`

- A run [Slint preview 47382893612](https://github.com/croquete1/obdium/actions/runs/47382893612) passou em Linux e falhou em Windows no job 145215630288, na fase `AwaitStale`. O log vai de 17:12:41.808 a 17:13:00.688 (cerca de 18,9 s de execução do smoke). O limite interno anterior era 15 s; como só registava a fase, a run não permite distinguir expiração do limite de falha do estado stale. A margem do limite interno é a hipótese operacional principal, não uma causa demonstrada pelo log.
- O smoke mantém agora a fase quando um estado intermédio ainda não está pronto, expira aos 25 s e regista motivo, fase, tempos e estado sintético da UI. O watchdog do workflow Windows continua em 30 s, com 5 s para terminar o processo após timeout. A política de amostra obsoleta de 5 s e a lógica da sessão de diagnóstico não mudaram.
- No Windows local, com Rust 1.100.0 e `backend/target` reutilizado, passaram `cargo +1.100.0 test --manifest-path experiments/slint-preview/Cargo.toml --target-dir backend/target --locked` (42 testes), `cargo +1.100.0 clippy --manifest-path experiments/slint-preview/Cargo.toml --all-targets --target-dir backend/target --locked -- -D warnings`, build release e três smoke tests de janela nativa (5.604 s, 5.552 s, 5.572 s). Os três `cargo fmt -- --check` de backend, core e preview e `git diff --check` passaram. CI do novo head ainda pendente.
- Este ajuste não conclui F22.03: revisão/aceitação independente, paridade da aplicação, acessibilidade completa, migração/preservação SQLite, instalação/rollback e bloqueios de #15 continuam pendentes. Não houve merge para `main`; Tauri mantém-se operacional.

## Sincronização com a `main` atual (`9e20002`)

- Depois do merge #138, `origin/main` avançou de `d3101f6` para `9e20002c89b44ddd2ebe488913fdbd269803f7b2`. A comparação dos 33 módulos relocados encontrou apenas `replay.rs` diferente. `obd.rs` e `pid/engine.rs`, incluindo as regressões de óleo OEM indicadas pelo mantenedor, já tinham blobs idênticos aos atuais.
- `backend/core/src/replay.rs` foi atualizado para o blob atual de `backend/src/replay.rs` (`b77415adc108d8bd5cad95e2eca2f49711b1b25f`); verificação final confirmou 33/33 módulos idênticos. A atualização do #138 mantém replay somente de leitura, limita a leitura a 16 MiB e acrescenta cinco regressões. Não mudou qualquer manifesto ou lockfile.
- No Windows, com Rust 1.100.0, passaram core (280 testes + 2 headless), desktop/Tauri (280 core + 9 Tauri), os 42 testes próprios do preview Slint, Clippy `-D warnings` nos três manifestos, build release desktop e build release do preview. O smoke nativo passou três vezes após esta sincronização (5.585 s, 5.553 s e 5.556 s). Os três format checks, House Rules 11/11, checker estrutural e `git diff --check` passaram; metadata locked dos três manifestos passou.
- #73 continua stacked em #15 (`eb71ec1`), sem retarget. À consulta mais recente, #15 continuava draft, com base `main` `d3101f6` apesar de `origin/main` estar em `9e20002`; GitHub reportava `mergeable=true`, o que não satisfaz aceitação, revisão formal ou auditoria estrita pendentes. #73 não tem review formal e aguarda CI exact-head; a sincronização/aceitação do parent é bloqueio concreto à integração. Não houve merge para `main`; Tauri continua operacional.

## Armazenamento

Os testes usaram `backend/target` partilhado; não foi criado `experiments/slint-preview/target`. O target ativo cresceu de 9.237.029.835 para 9.743.664.298 bytes e `backend/core/target` de 745.691.071 para 781.880.283 bytes. O C: tinha 93.932.945.408 bytes livres na medição após testes. Os targets foram mantidos por serem caches ativos. `scripts/__pycache__` pré-existente foi preservado; não houve limpeza destrutiva.

Na correção do smoke, `backend/target` passou de 9.743.664.298 para 9.744.031.097 bytes (+366.799); `backend/core/target` ficou em 781.880.283 bytes. O espaço livre em C: passou de 93.881.729.024 para 93.777.592.320 bytes (−104.136.704); a variação do disco não é atribuída apenas a este worktree. Os caches continuam ativos e foram mantidos; `__pycache__` preexistente foi preservado. Na validação final, `backend/target` cresceu de 9.744.031.097 para 9.744.046.651 bytes (+15.554), e `backend/core/target` ficou estável. O espaço livre em C: subiu de 93.777.592.320 para 93.854.257.152 bytes (+76.664.832); essa variação não é atribuída a uma limpeza deste worktree.

Na sincronização com a `main` `9e20002` e respetiva validação, `backend/target` passou de 9.744.046.651 para 9.790.995.237 bytes (+46.948.586); `backend/core/target` passou de 781.880.283 para 786.576.970 bytes (+4.696.687). O espaço livre em C: passou de 93.854.257.152 para 93.789.675.520 bytes (−64.581.632); esta variação não é atribuída apenas ao worktree. Os dois targets são caches ativos e foram mantidos; não foi criado `experiments/slint-preview/target` nem feita limpeza global.

## Validação local após o parent #15 945f5da — 04/12/2026

- O PR #15 aponta agora para 945f5daa5844f669f2ce590f52191c7480a1fff8, sobre main 9e20002c89b44ddd2ebe488913fdbd269803f7b2. No head exato passaram [CI 47418330523](https://github.com/croquete1/obdium/actions/runs/47418330523) em Windows/Linux, [Slint preview 47418330493](https://github.com/croquete1/obdium/actions/runs/47418330493), [House Rules 47418330483](https://github.com/croquete1/obdium/actions/runs/47418330483), [Rust format 47418330576](https://github.com/croquete1/obdium/actions/runs/47418330576) e [evidência da main 47418330500](https://github.com/croquete1/obdium/actions/runs/47418330500).
- A auditoria local atualizada (cargo audit --file experiments/slint-preview/Cargo.lock --deny warnings) analisou 562 dependências: zero vulnerabilidades conhecidas e quatro avisos unmaintained sem atualização corrigida disponível (chrono, zbus_names, zvariant, zvariant_derive); terminou com código 1. ttf-parser deixou de surgir nesta auditoria. Nenhum aviso foi suprimido.
- O merge local normal de #15 em #73 está em 75d0d7c2986f5d3e90d2eafe3bb5e08763241c26; #73 continua baseado em #15 e contém os 33 módulos partilhados. No Windows passaram: fmt e metadata locked nos três manifestos; 280 testes core + 2 headless, 280 testes core + 9 Tauri e 42 testes Slint; Clippy -D warnings nos três; builds release Tauri e Slint; smoke nativo de janela; House Rules 11/11, checker estrutural e git diff --check. A fixture Bash/JQ do guard de fonte não foi executada localmente; exige CI Windows/Linux do novo head.
- A validação não conclui F22.03 nem autoriza integração: falta CI exact-head para #73, auditoria RustSec sem avisos, revisão formal, paridade da aplicação, aceitação de acessibilidade/leitor de ecrã, cobertura Wayland, sessão ligada ao core, migração e recuperação SQLite e instalação/upgrade/rollback. #15 e #73 permanecem draft; Tauri continua operacional.

### Armazenamento deste lote

Antes: backend/target tinha 12.316.037.243 bytes; C: tinha 104.345.120.768 bytes livres. Depois: backend/target 12.364.976.798 bytes, backend/core/target 786.846.013 bytes e experiments/slint-preview/target 4.975.070.577 bytes; C: tinha 99.079.688.192 bytes livres. A variação livre observada foi −5.265.432.576 bytes e não é atribuída apenas a este worktree. Os targets foram mantidos por serem caches ativos da cadeia Slint. Os três JSON gerados por Tauri foram repostos ao HEAD após confirmar que o build os tinha alterado; caches Python preexistentes foram preservados e não houve limpeza global.
