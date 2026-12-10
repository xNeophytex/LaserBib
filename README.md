# LaserBib

Lokale Bibliothek für Laserdateien auf Windows. Durchsucht Ordner, zeigt eine
Vorschau in Millimetern und übergibt Dateien an LightBurn, LaserGRBL oder
RDWorks.

Deutsch · [English](#english)

## Funktionen

- Ordner verbinden, Unterordner mitlesen, Ordner ausschließen
- Karten mit Vorschau, Maßen, Dateigröße und Format
- Suche über Name, Material, Notiz und Tags, Filter und Sortierung
- Kachel- und Zeilenansicht
- Sammlungen, Notizen, Favoriten, Verlauf „zuletzt geöffnet“
- Umbenennen, Verschieben, Papierkorb, Im Explorer zeigen
- Maschinenprofile mit Bettgröße und Prüfung „passt / passt nicht“
- Material und Stärke als eigene Felder, Vorschlag aus dem Ordnernamen
- Einstellungsblatt aus LightBurn-Dateien: Lage, Speed, Leistung, Durchgänge
- Schnittlänge und geschätzte Jobdauer
- Prüfung vor dem Job: Maße, Bett, Material, fehlende Vorschau, Doppelte
- Job-Sheet als PNG exportieren
- Sofort-Vorschau: Datei aus dem Explorer ins Fenster ziehen
- Hell („Werkstatt“) und dunkel („Nachtschicht“), Deutsch und Englisch
- Tray, Autostart, Vorschau-Cache auf Platte
- Update-Prüfung über GitHub-Releases

## Formate

| Format | Vorschau | Zusatz |
| --- | --- | --- |
| SVG | ja, maßstabsgetreu | Maße aus `viewBox`, Pfadlänge im Fenster |
| DXF | ja | Einheiten, Layer, Blöcke, SPLINE, Bulge-Bögen |
| LBRN2 / LBRN | ja | Lagen mit Speed, Leistung, Durchgängen, Intervall, Notizen |
| PDF / AI | ja, erste Seite | Seitengröße in mm |
| PLT / HPGL | ja | Stifte als Lagen |
| G-Code (`.nc`, `.gcode`, `.tap`, `.ngc`) | ja | G0–G3, Zoll und Millimeter |
| PNG, JPG, BMP, WebP | ja | mm aus DPI |
| EPS, CDR, RD/RLD | nein | nur Dateiangaben |

Grenzen: SVG 20 MB, DXF 60 MB, G-Code 40 MB, sonst 40 MB. G-Code höchstens
500 000 Segmente.

## Bauen

```bash
npm install
npm run dev          # Entwicklungsfenster
npm run lint:rust    # Clippy, jede Warnung bricht ab
npm run build        # Release EXE und NSIS-Installer
```

Ergebnis:

- `src-tauri/target/release/laserbib.exe` – Programm
- `src-tauri/target/release/bundle/nsis/LaserBib_<Version>_x64-setup.exe` – Installer

Die portable Variante entsteht, wenn die EXE „portable“ im Namen trägt. Dann
liegen `config.json` und `cache/` neben der EXE. Fertige Dateien liegen in
`release/`.

## Daten

- Einstellungen: `%APPDATA%\de.laserbib.app\config.json`
- Vorschaucache: `%LOCALAPPDATA%\de.laserbib.app\cache`
- Portable: `config.json` und `cache/` neben der EXE

Die Einstellungen lassen sich in der App über „Datenordner öffnen“ erreichen.

## Aufbau

- `src-tauri/src/main.rs` – Fenster, Tray, Befehle
- `src-tauri/src/config.rs` – Einstellungen und Pfade
- `src-tauri/src/scan.rs` – Ordnerscan, Index, Material aus Ordnernamen
- `src-tauri/src/preview/` – je Format ein Modul, gemeinsame Zeichenfläche
- `src-tauri/src/shell.rs` – Öffnen, Zeigen, Umbenennen, Verschieben, Papierkorb
- `public/` – Oberfläche ohne Bundler, Schriften und pdf.js lokal
- `.github/workflows/windows.yml` – Bau bei Tag `v*`, Release mit Installer und portabler EXE

## Noch offen

- Kontextmenü im Windows-Explorer: braucht eine Shell-Erweiterung.
- Offene Pfade und Elemente unter 0,3 mm werden noch nicht erkannt.

---

## English

LaserBib is a local Windows app for laser files. It scans folders, shows a true
millimetre preview and hands files to LightBurn, LaserGRBL or RDWorks.

Highlights: folder library with search and filters, collections, notes,
favourites, machine bed check, material and thickness, LightBurn layer settings,
cut length and time estimate, pre-job check, PNG job sheet, drag and drop
preview, light and dark themes, German and English, tray, autostart and an
update check via GitHub releases.

Formats: SVG, DXF, LBRN2/LBRN, PDF/AI (first page), PLT/HPGL, G-code, raster
images. EPS, CDR and RD/RLD are listed without a preview.

Build with `npm install`, `npm run dev` and `npm run build`. Settings live in
`%APPDATA%\de.laserbib.app`, previews in `%LOCALAPPDATA%\de.laserbib.app`. An
EXE with “portable” in its name keeps `config.json` and `cache/` next to the EXE.

Known gaps: no Windows Explorer context menu, and open paths or elements below
0.3 mm are not detected.
