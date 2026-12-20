# sketchup-rewrite

Eine Open-Source-Alternative zu SketchUp, geschrieben in Rust.
Das Programm heißt `skizze`.

![Die Oberfläche von skizze mit dem Beispielhaus](docs/oberflaeche.png)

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

## Fertige Programme

Unter [Releases](https://github.com/dmundil/sketchup-rewrite/releases) liegen fertige Programme:

| System | Datei | Start |
|---|---|---|
| Windows | `skizze-…-windows-x86_64.zip` | Entpacken, `skizze-gui.exe` doppelklicken |
| macOS (Intel und Apple Silicon) | `skizze-…-macos-universal.zip` | Entpacken, `skizze.app` mit Rechtsklick → Öffnen starten |
| Linux (empfohlen) | `skizze-…-linux-x86_64.flatpak` | Doppelklick öffnet das Software-Center, dort „Installieren“. Danach steht skizze im Startmenü. |
| Linux (ohne Flatpak) | `skizze-…-linux-x86_64.tar.gz` | Entpacken, `./skizze-gui` |

**Flatpak:** Linux Mint, Fedora und viele andere Distributionen können Flatpaks ab Werk installieren.
Unter Ubuntu muss Flatpak erst eingerichtet werden ([Anleitung](https://flathub.org/setup/Ubuntu)).
Im Terminal geht es auch so:

```sh
flatpak install --user skizze-0.1.0-linux-x86_64.flatpak
```

Die Datei holt sich die nötige Laufzeitumgebung von Flathub. Neue Versionen kommen nicht von
selbst: Für ein Update die neue `.flatpak`-Datei herunterladen und genauso installieren.

**Signatur und Herkunft:** Jede Datei hat eine Herkunftsbescheinigung von GitHub über
[Sigstore](https://www.sigstore.dev/). Sie belegt, dass die Datei aus diesem Repo von GitHub Actions
gebaut wurde ([GitHub-Doku](https://docs.github.com/de/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)):

```sh
gh attestation verify skizze-0.1.0-macos-universal.zip --repo dmundil/sketchup-rewrite
```

Dazu gibt es `SHA256SUMS.txt` mit Prüfsummen. Die macOS-App ist nur ad-hoc signiert, Windows-Dateien
sind nicht mit einem Zertifikat signiert. Deshalb warnen macOS (Gatekeeper) und Windows (SmartScreen)
beim ersten Start. Unter macOS hilft Rechtsklick → Öffnen oder
`xattr -dr com.apple.quarantine skizze.app`, unter Windows „Weitere Informationen“ → „Trotzdem
ausführen“. Eine Signatur ohne Warnung braucht eine Apple Developer ID bzw. ein Code-Signing-Zertifikat.

## Ausprobieren

Voraussetzung ist eine aktuelle Rust-Toolchain (Rust 1.88 oder neuer, wegen Edition 2024 und `let`-Ketten).

```sh
cargo run --release -p skizze-gui                       # Oberfläche mit Maus-Werkzeugen
cargo run --release -p skizze-gui -- examples/haus.skz  # mit dem Beispielhaus
cargo run --release -p skizze -- examples/haus.skz      # Kommandozeile: schreibt haus.svg und haus.obj
cargo test                                              # alle Tests
```

Unter Linux braucht die Oberfläche `libxkbcommon-x11` (Paket `libxkbcommon-x11-0`) oder Wayland.

### Bedienung mit der Maus

| Taste | Werkzeug | So geht's |
|---|---|---|
| Leertaste | Auswahl | Fläche oder Kante anklicken, Umschalt fügt hinzu, Entf löscht |
| L | Linie | Punkte anklicken; geschlossene Schleifen werden Flächen |
| R | Rechteck | Zwei Ecken anklicken, auf dem Boden oder auf einer Fläche |
| C | Kreis | Mittelpunkt, dann Radius |
| P | Drücken/Ziehen | Fläche anklicken, Maus bewegen, klicken |
| M | Verschieben | Punkt, Kante, Fläche oder Auswahl greifen und ablegen |
| E | Radiergummi | Kante oder Fläche anklicken |
| T | Maßband | Zwei Punkte anklicken |
| O / H | Orbit / Schwenken | Ziehen; außerdem mittlere Maustaste (mit Umschalt: schwenken) und Mausrad zum Zoomen |
| Z | Alles zeigen | |

Der Zeiger rastet an Endpunkten, Mittelpunkten, Kanten und Flächen ein und folgt den Achsen
(rot, grün, blau), wenn man in ihre Richtung zeigt. Während einer Operation kann man einfach eine
Zahl tippen und Enter drücken, um ein exaktes Maß zu setzen, z. B. `2,5` für die Höhe beim
Drücken/Ziehen oder `4;3` für ein Rechteck. Esc bricht ab, Strg+Z macht rückgängig. Über
Ansicht → Befehlszeile lassen sich auch Skriptbefehle eintippen.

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
| `kernel/src/pick.rs` | Einrasten und Auswählen mit der Maus |
| `kernel/src/triangulate.rs` | Zerlegt Flächen mit Löchern in Dreiecke |
| `cli/` | Kommandozeilenprogramm `skizze` |
| `gui/src/tools.rs` | Die Maus-Werkzeuge, ohne Fensterbibliothek testbar |
| `gui/src/main.rs` | Fenster, Menüs und Zeichnen mit [egui](https://github.com/emilk/egui) |

Der Kern macht selbst keine Ein- und Ausgabe. So nutzen Kommandozeile und Oberfläche
denselben Kern, und er lässt sich ohne Dateisystem testen.

## Nächste Schritte

- Darstellung über die Grafikkarte mit Tiefenpuffer statt Maleralgorithmus
- Werkzeuge Drehen und Skalieren mit der Maus, Datei-Dialoge des Systems
- Koplanare Nachbarflächen nach Drücken/Ziehen verschmelzen
- Gruppen und Komponenten, Bemaßung, Material und Farben
- Ein eigenes Dateiformat neben den Skripten

## Lizenz

[MIT](LICENSE)
