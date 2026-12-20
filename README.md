# sketchup-rewrite

Eine Open-Source-Alternative zu SketchUp, geschrieben in Rust.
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

Voraussetzung ist eine aktuelle Rust-Toolchain (Rust 1.88 oder neuer, wegen Edition 2024 und `let`-Ketten).

```sh
cargo run --release -- examples/haus.skz   # Skript ausführen: schreibt haus.svg und haus.obj
cargo run --release                        # interaktiv, Befehle zeilenweise eintippen
cargo test                                 # 29 Tests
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
| `kernel/` | Bibliothek mit dem Geometrie-Kern |
| `kernel/src/math.rs` | Vektoren, Drehungen, Normalen |
| `kernel/src/model.rs` | Punkte, Kanten, Flächen mit Löchern, alle Modellierwerkzeuge |
| `kernel/src/camera.rs` | Orbit, Schwenken, Zoom, Perspektive |
| `kernel/src/render.rs` | SVG-Renderer (Maleralgorithmus, Vorder- und Rückseitenfarbe) |
| `kernel/src/obj.rs` | OBJ-Export und -Import |
| `kernel/src/script.rs` | Befehlssprache mit Rückgängig; Dateizugriff nur über das `Files`-Trait |
| `cli/` | Das Programm `skizze` |

Der Kern macht selbst keine Ein- und Ausgabe. So lässt er sich ohne Dateisystem testen
und später unverändert hinter eine grafische Oberfläche hängen.

## Nächste Schritte

- Eine grafische Oberfläche mit Maus-Werkzeugen und Echtzeit-3D-Ansicht
- Koplanare Nachbarflächen nach Drücken/Ziehen verschmelzen
- Gruppen und Komponenten, Bemaßung, Material und Farben
- Ein eigenes Dateiformat neben den Skripten

## Lizenz

[MIT](LICENSE)
