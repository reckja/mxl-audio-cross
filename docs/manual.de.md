# Handbuch

Anleitung zum MXL Audio Cross: eine Audio-Kreuzschiene für MXL. Sie baut neue Audio-Sender aus den Kanälen bestehender Flows. Sie mischt nie. Englisch: [manual.md](manual.md).

> **Stand:** erster UI-Entwurf. Er läuft mit Demo-Daten und hat noch kein Backend. Routing, Abhören und Signallampen sind simuliert. Die Abschnitte unten sagen, was die fertige Funktion tut und was der Entwurf heute kann.

## Schnellstart

1. **+ Eingang** fügt eine Quelle hinzu: einen Flow aus der Registry wählen (oder noch keinen), Namen und Bemerkung eingeben.
2. **+ Ausgang** legt einen neuen Sender an: Name, Format (Mono, Stereo, LCR, 5.1, 7.1, 16 ch oder Custom) und Kanalzahl.
3. Klicke einen **Kreuzpunkt** (den Kreis, wo sich eine Eingangszeile und eine Ausgangsspalte treffen), um diesen Eingangskanal auf diesen Ausgangskanal zu legen. Nochmals klicken löscht ihn.
4. Mit den **Kopfhörern** im Zeilen- oder Spaltenkopf hörst du einen Kanal ab.
5. Speichere das Routing als **Szene**, um es später abzurufen.

## Begriffe

- **Eingang.** Ein MXL-Audio-Flow (float32, 48 kHz), den die Funktion liest. Seine Kanalzahl bestimmt der Flow.
- **Ausgang.** Ein neuer MXL-Audio-Flow, den die Funktion schreibt und als NMOS-Sender anmeldet. Seine Kanalzahl ist fest. Eine andere Kanalzahl ist ein neuer Ausgang mit neuem Flow und neuem Sender.
- **Kreuzpunkt.** Verbindet einen Eingangskanal mit einem Ausgangskanal. **Jeder Ausgangskanal hat höchstens eine Quelle.** Ein Eingangskanal kann beliebig viele Ausgangskanäle speisen. Ausgangskanäle ohne Quelle führen Stille.
- **Kein Mischen.** Kanäle werden kopiert, nie addiert. Das hält die Last klein und das Ergebnis bitgenau.
- **Fehlender Eingang.** Wird ein Eingangs-Flow nicht geliefert, führen die belegten Ausgangskanäle Stille und zeigen eine gestrichelte Lampe. Der Ausgang läuft weiter.

## Kopfzeile

| Bedienelement | Was es tut |
| --- | --- |
| **+ Eingang / + Ausgang** | Eingang oder Ausgang hinzufügen |
| **Szenen** | Szene wählen und **Abrufen**. **Speichern…** legt das aktuelle Routing ab, **Löschen** entfernt die gewählte Szene (zweimal drücken) |
| Zähler | Anzahl Eingänge, Ausgänge und belegter Ausgangskanäle |
| **Einstellungen** | Umschalt-Fade und Zurücksetzen der Demo-Daten |
| **Handbuch** | Dieses Handbuch in einem eigenen Fenster |
| **Auto / Hell / Dunkel** | Darstellung. Auto folgt dem System |
| **EN / DE** | Sprache |

## Die Matrix

- **Zeilen** sind die Kanäle der Eingänge, gruppiert nach Eingang. Der Pfeil rechts im Eingangskopf klappt die Gruppe zu. Ein Punkt in einer zugeklappten Zeile zeigt, welche Ausgangskanäle der Eingang speist.
- **Spalten** sind die Kanäle der Ausgänge, gruppiert nach Ausgang. Jeder Gruppenkopf zeigt Name, Bemerkung, die Zahl der belegten Kanäle (zum Beispiel `9/16`) und die Tags.
- Über einem Kreuzpunkt werden seine Zeile und Spalte hervorgehoben.
- **Tastatur:** Tab springt in die Matrix, die Pfeiltasten bewegen zwischen den Kreuzpunkten, Pos1 und Ende springen zur ersten und letzten Spalte, Leertaste oder Enter setzt oder löscht den Kreuzpunkt.

## Ein- und Ausgänge

- Der **Stift** öffnet den Editor: Name, Bemerkung und der Name jedes Kanals. Die Kanalzahl lässt sich nicht ändern.
- **Löschen** (rot, zweimal drücken) entfernt den Ein- oder Ausgang. Belegungen, die ihn nutzten, werden gelöscht.
- Das **x** im Ausgangskopf löscht alle Belegungen dieses Ausgangs (zweimal drücken).
- Das Status-Chip eines Eingangs zeigt **online** oder **fehlt**. In der Demo wechselt ein Klick den Zustand, so siehst du, wie ein fehlender Eingang aussieht.

## Bemerkungen und Tags

- Jeder Ein- und Ausgang hat eine **Bemerkung**. Sie steht unter dem Namen und als Tooltip.
- Ein **Tag** markiert eine Gruppe von Kanälen eines Ein- oder Ausgangs, zum Beispiel *Kommentar* oder *Hall*. Öffne ihn mit der **Tag**-Taste, gib dem Tag einen Namen und eine Bemerkung und wähle seine Kanäle. Ein Kanal kann mehrere Tags haben.
- Tags erscheinen als Chips in den Kanalzeilen (Eingänge) und im Gruppenkopf mit ihren Kanalnummern (Ausgänge). Die Bemerkung eines Tags ist sein Tooltip.

## Abhören

Die **Kopfhörer** im Kanalkopf hören genau diesen Kanal ab, an einem Eingang oder an einem Ausgang. Es spielt immer nur ein Kanal. Die Leiste unten nennt ihn und stoppt ihn.

In diesem Entwurf ist der Ton ein **Testton**. Die fertige Funktion nutzt pro abgehörtem Kanal einen WebRTC-Stream (WHEP), wie der Monitor von aPlay.

## Signallampen

Jeder Kanal hat eine Lampe: dunkel heisst kein Signal, grün heisst Signal, rot heisst Übersteuerung (bleibt 1,5 s), ein gestrichelter amberfarbener Ring heisst, die Quelle fehlt. Das ist eine leichte Anzeige, kein Pegelmeter. Im Entwurf sind die Werte simuliert.

## Szenen

Eine Szene speichert das komplette Routing aller Ausgänge. **Abrufen** setzt es genau so: Kanäle, die die Szene nicht enthält, werden unbelegt. Ausgänge, die nach dem Speichern der Szene dazukamen, werden beim Abrufen geleert. Die Szenen bleiben in diesem Browser, bis das Backend sie speichert.

## Einstellungen

**Umschalt-Fade** (0 bis 5 ms) ist die Überblendung, wenn ein Kreuzpunkt wechselt. 0 ist hartes Umschalten an der Commit-Grenze. Der Wert wird für später gespeichert, der Entwurf hat keine Audio-Engine.

## Darstellung und Sprache

**Auto** folgt der Systemeinstellung, **Hell** und **Dunkel** legen sie fest. Die Wahl bleibt in diesem Browser erhalten und gilt auch für dieses Handbuch. Die Sprache schaltet die ganze Seite um.

## Was es noch nicht gibt

- Das Backend: MXL-Flows, der Audio-Thread, NMOS IS-04 und IS-05 und die Channel-Mapping-API (IS-08).
- Das echte WebRTC-Abhören.
- Die echte Signalerkennung.
- Gemeinsame Szenen und Zustand auf dem Server.
