# OBS-Browserquellen-Assistent – 2.0.81

Automatisch eingerichtet werden:

- ccs_start_scene
- ccs_live_status
- ccs_follower_goal
- ccs_spotify
- ccs_end_stats

Vorhandene Quellen werden aktualisiert und nicht doppelt angelegt.

## OBS-Browser-Dock in Tauri

1. CastingCouch starten und mit OBS auf demselben Rechner verbinden.
2. In CastingCouch unter **Overlay → OBS-Dock** die URL kopieren. Beim Standardport lautet sie `http://127.0.0.1:8765/obs-dock`.
3. In OBS unter **Docks → Benutzerdefinierte Browser-Docks** die URL eintragen und das Dock öffnen.
4. Ein Canvas wählen und **Zur Szene hinzufügen** klicken. Das Dock legt eine Browserquelle mit der gespeicherten Canvas-Größe in der angezeigten OBS-Programmszene an, auch im Studio-Modus. Hat die Programmszene gewechselt, aktualisiert das Dock das Ziel und wartet auf einen erneuten Klick.

CastingCouch liefert das Dock und die Overlay-Ansichten während der Laufzeit aus. Nach einer Änderung des Overlay-Ports muss die Dock-URL in OBS angepasst werden.
