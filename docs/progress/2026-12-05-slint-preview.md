# F22.02 — checkpoint do preview Slint

Data: 05/12/2026. PR [#15](https://github.com/croquete1/obdium/pull/15), head `945f5daa5844f669f2ce590f52191c7480a1fff8`, base `main` `9e20002c89b44ddd2ebe488913fdbd269803f7b2`.

## Aceitação do preview isolado

O candidato mantém um executável Slint separado, runtime/compiler 1.19.1 fixado, lockfile versionado, amostras sintéticas e sem transporte/ECU, persistência diagnóstica ou alteração ao cutover. O build legado Tauri continua intacto. A matriz ativa Windows/Linux passou; macOS permanece suspenso por política. O smoke nativo testa a janela Windows e, em Linux/X11, AT-SPI com controlos rotulados, foco de teclado e ativação por Space/Enter; o smoke observou 22 nós acessíveis. Isto cobre o escopo F22.02 do preview. Não comprova paridade do produto, leitor de ecrã completo, Wayland, sessão real, persistência, instalação/upgrade/rollback, nem F22.03–09.

No head exato `945f5da`, passaram [CI Rust 47421694700](https://github.com/croquete1/obdium/actions/runs/47421694700), [Slint preview 47418330493](https://github.com/croquete1/obdium/actions/runs/47418330493), [House Rules 47418330483](https://github.com/croquete1/obdium/actions/runs/47418330483), [Rust format 47418330576](https://github.com/croquete1/obdium/actions/runs/47418330576) e [evidência de push da main 47418330500](https://github.com/croquete1/obdium/actions/runs/47418330500). Não foi usada viatura ou adaptador físico.

O `cargo audit --file experiments/slint-preview/Cargo.lock --deny warnings --json` foi executado no mesmo head com base RustSec atualizada em 05/12/2026 00:15 CET. Resultado: 564 dependências, zero vulnerabilidades conhecidas e quatro avisos `unmaintained` (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`); as advisory entries não indicam versão corrigida. Sem suppressões; o comando termina com código 1 por `--deny warnings`. A proveniência dos patches locais Slint/Winit/SCTK, checksums e licenças de código/fonte incorporado está documentada nos respetivos `OBDIUM-PATCH.md`; a auditoria SPDX completa de F22.08 continua por concluir.

A revisão formal ainda não foi submetida. A PR pode avançar para review como prova isolada; o merge depende da revisão requerida pela regra 33 ou da exceção de mantenedor único devidamente registada, e de todos os gates aplicáveis. F22.02 não é marcada DONE antes da integração. Tauri permanece operacional; não há autorização de cutover.

## Recursos do ambiente

No início das amostras deste lote, C: indicava 55.127.384.064 bytes livres; depois da auditoria, 52.432.162.816 bytes. A pasta `experiments/slint-preview/target` deste worktree ocupa 0 bytes e não havia processos `cargo.exe`/`rustc.exe` no último registo. Uma varredura recursiva de todos os `target` foi interrompida após o processo medidor consumir 28 segundos de CPU; nenhuma cache ou worktree foi apagada e foram recuperados 0 bytes. A causa da variação de espaço livre permanece desconhecida; os targets Slint compartilhados não foram novamente medidos neste lote.
