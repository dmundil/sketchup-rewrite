# sketchup-rewrite

Eine Open-Source-Alternative zu SketchUp, geschrieben in [Rattle](https://github.com/anthropics/rattle).
Das Programm heißt `skizze`.

![Beispielhaus, gerendert von skizze](examples/haus.svg)

## Was es kann

Der Kern bildet die Grundwerkzeuge eines Modellierers mit Drücken/Ziehen nach:

| Werkzeug | Befehl | Verhalten |
|---|---|---|
| Linie | `line` | Linienzug; schließt er eine ebene Schleife, entsteht eine Fläche. Eine Linie quer über eine Fläche teilt sie. Punkte rasten an vorhandenen Punkten ein und teilen Kanten, auf denen sie liegen. |
| Rechteck | `rect`, `rect3` | Rechteck in der Grundebene oder in beliebiger Lage. Liegt es in einer Fläche, wird es dort zum Loch mit eigener Fläche. |
| Kreis / Vieleck | `circle` | Regelmäßiges n-Eck in beliebiger Ebene |
| Drücken/Ziehen | `pushpull` | Aus einer freien Fläche wird ein Körper; eine Fläche eines Körpers wird heraus- oder hineingeschoben (Taschen, Anbauten). |
| Verschieben / Kopieren | `move`, `copy` | Angrenzende Geometrie dehnt sich mit (z. B. First anheben für ein Satteldach). |
| Drehen / Skalieren | `rotate`, `scale` | Um eine beliebige Achse bzw. einen Fixpunkt |
| Radiergummi | `erase` | Kante samt anliegender Flächen, einzelne Fläche oder alles |
| Maßband | `measure`, `area`, `info` | Abstände, Flächeninhalt, Größe und Volumen |
| Kamera | `orbit`, `pan`, `zoom`, `fit`, `view` | Kreisen, Schwenken, Zoomen, Alles zeigen, Standardansichten |
| Rückgängig | `undo`, `redo` | Beliebig viele Schritte |
| Ausgabe | `render`, `export`, `import` | SVG-Bild (schattiert, mit Achsen), Wavefront-OBJ hin und zurück |

Flächen lassen sich wie per Klick auswählen: `at x y z` wählt die Fläche unter einem Punkt,
`last` die zuletzt erzeugte, `#N` eine Nummer. `help` listet alle Befehle.

## Ausprobieren

```sh
skizze examples/haus.skz   # Skript ausführen: schreibt haus.svg und haus.obj
skizze                     # interaktiv, Befehle zeilenweise eintippen
```

Ein Skript ist zugleich das Speicherformat eines Modells. [`examples/haus.skz`](examples/haus.skz)
baut das Haus oben in 15 Zeilen:

```
rect 0 0 8 6              # Grundfläche 8 × 6
pushpull last 3           # auf 3 hochziehen
line 0 3 3 8 3 3          # Firstlinie teilt die Dachfläche
move edge at 4 3 3 0 0 2  # First anheben: Satteldach
rect3 3.4 0 0  1.2 0 0  0 0 2.1
pushpull last -0.3        # Tür in die Wand drücken
```

## Aufbau

| Pfad | Inhalt |
|---|---|
| `kernel/src/math.rs` | Vektoren, Drehungen, Normalen |
| `kernel/src/model.rs` | Punkte, Kanten, Flächen mit Löchern, alle Modellierwerkzeuge |
| `kernel/src/camera.rs` | Orbit, Schwenken, Zoom, Perspektive |
| `kernel/src/render.rs` | SVG-Renderer (Maleralgorithmus, Vorder- und Rückseitenfarbe) |
| `kernel/src/obj.rs` | OBJ-Export und -Import |
| `kernel/src/script.rs` | Befehlssprache mit Rückgängig; Dateizugriff nur über das `Files`-Trait |
| `cli/src/main.rs` | Das Programm `skizze` |

Der Kern macht selbst keine Ein- und Ausgabe. Das hält ihn klein und ist die Voraussetzung,
später Teile mit Rattle-Verträgen zu beweisen.

## Zur Sprache Rattle

Rattle ist Anthropics Rust-ähnliche, abhängig typisierte Sprache, deren Compiler Programme bis
hinunter zum x86-Maschinencode verifiziert. Sie erschien am 17. Dezember 2026 als nicht gewartete
Research Preview ([Repo](https://github.com/anthropics/rattle),
[Runtime Wire](https://runtimewire.com/article/anthropic-makes-rust-like-rattle-public-as-an-unmaintained-research-preview)).

Der Code ist im **Rust-Dialekt** von Rattle geschrieben (Dateiendung `.rs`). Laut
[Rattles Leitfaden](https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md) ist das der
einfachste Einstieg: Rattle übersetzt solchen Code und beweist ihn speichersicher, ohne Verträge oder
Handbeweise. Überläufe und falsche Indizes führen dort zum Abbruch statt zu einer Beweispflicht, und
Gleitkommazahlen dürfen NaN sein. Das ist für Geometrie mit `f64` wichtig, weil in reinem Rattle
jede Gleitkommaoperation einen Beweis verlangt, dass kein NaN entsteht. Einzelne Module lassen sich
später nach `.rt` umbenennen und mit `requires`/`ensures` versehen.

Weil der Dialekt gewöhnliches Rust annimmt, laufen dieselben Dateien auch mit Cargo. Das nutzen wir
für schnelle Tests:

```sh
cargo test                    # 29 Tests: Werkzeuge, Volumen, Kamera, Renderer, OBJ, Skripte
cargo run --release -- examples/haus.skz
```

### Mit Rattle bauen

Rattle läuft nur auf x86-64-Linux und wird über Bazel gesteuert. Einen fertigen Compiler gibt es
noch nicht: Er muss aus den Quellen gebootstrappt werden, was laut
[Rattles README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source)
vier bis sechs Stunden auf 12 Kernen mit 32 GiB Speicher dauert.

```sh
git clone https://github.com/anthropics/rattle ../rattle
(cd ../rattle/rattle && (cd ../antt && rustup target add x86_64-unknown-linux-musl) && ./bootstrap.sh)
bazel build //cli:skizze      # übersetzt und prüft die Beweise
bazel-bin/cli/skizze examples/haus.skz
```

> **Stand:** Der Rattle-Build ist noch nicht ausprobiert, weil die Entwicklungsumgebung für den
> Bootstrap zu klein ist. Getestet ist der Code bisher mit Cargo. Die Bazel-Dateien folgen Rattles
> Vorlage [`tests/outside`](https://github.com/anthropics/rattle/tree/main/rattle/tests/outside).

## Nächste Schritte

- Build mit dem Rattle-Compiler auf einem passenden Rechner und kleine Anpassungen an Rattles
  Standardbibliothek, wo ihr Methoden fehlen
- Eine grafische Oberfläche: Rattle hat keine Grafikbibliothek, aber Linux-Systemaufrufe; denkbar ist
  ein X11-Client über einen Unix-Socket oder eine Web-Oberfläche, die mit `skizze` spricht
- Koplanare Nachbarflächen nach Drücken/Ziehen verschmelzen, Gruppen und Komponenten, Bemaßung
- Verträge für die ganzzahlige Topologie (Schleifen, Kanten, Löcher) in reinem Rattle

## Lizenz

[MIT](LICENSE)
