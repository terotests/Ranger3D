# Ohjeet AI-avustajille

- Tämä repo on julkinen. Tänne tulee vain moottorikoodia (3D, shaderit, yhteinen ydin), ei pelejä, ei yksityistä sisältöä (perhekuvat, nimet, kotien paikat), ei Solar Pilotin pelikoodia (se on yksityisessä SolarPilot-repossa).
- RangerGames käyttää tätä `.deps/Ranger3D`:n kautta pinnattuna revisiona (`R3D_REV` RangerGamesin `scripts/setup.sh`:ssä). Muutoksen jälkeen RangerGamesiin tehdään PR, joka nostaa revision, ja RangerGamesin testit (`cargo test -p rg_engine`, `rg_cli test games`) ajetaan sitä vasten.
- `crates/rg_core` pysyy Rangerin tiukassa Rust-osajoukossa: `scripts/check-ranger.sh`.
- Puhelimen (Android, GLES 3) ja Questin build ei saa rikkoutua: `cargo check --target aarch64-linux-android -p rg_android` RangerGamesissa.
- Renderöintimuutoksen (rg_gl, shaderit, rg3d) näkee heti oikeana GL-kuvana RangerGamesin CLI:llä: `RANGER3D_DIR=../Ranger3D scripts/setup.sh`, sitten RangerGamesissa `cargo build --release -p rg_cli` ja `target/release/rg shot games <peli> --at 2 --out /tmp/a.png` (ennen/jälkeen: `rg compare`). Pilvessä GL on Mesa llvmpipe (kuva oikein, ajat eivät), Macilla ANGLE/Metal (oikeat GPU-ajat, `--bench 120`). Ohje: RangerGamesin `docs/cli.md`.
- Renderöintitestit: `tests/render/` (README). Uusi moottorin renderöintibugi saa ensin pienen testinäkymän tai tapauksen sinne (`run.sh`), sitten korjaus. CI ajaa jokaisen PR:n RangerGamesin mainia vasten (`.github/workflows/ci.yml`). Piirtopolkujen raportti: `rg shot --paths` ja `--vr`.
