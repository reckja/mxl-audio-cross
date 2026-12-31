# Handbuch

Anleitung zum MXL Audio Cross: eine Audio-Kreuzschiene für MXL. Sie baut neue Audio-Sender aus den Kanälen bestehender Flows. Sie mischt nie. Englisch: [manual.md](manual.md).

> **Stand:** erster UI-Entwurf. Er läuft mit Demo-Daten und hat noch kein Backend. Routing, Abhören und Signallampen sind simuliert. Die Abschnitte unten sagen, was die fertige Funktion tut und was der Entwurf heute kann.

## Schnellstart

1. **+ Von MXL** fügt einen Eingang hinzu. Jeder Eingang ist ein NMOS-Receiver mit stabilen IDs. Kanalzahl angeben, Name und Bemerkung sind optional. Das Format ergibt sich aus der Kanalzahl: 1 ist Mono, 2 ist Stereo, 4 ist Quad (L R Ls Rs), 6 ist 5.1, 8 ist 7.1, jede andere Zahl ist ein Block «N ch» mit den Kanalnamen 1…N. Bleibt der Name leer, folgt er dem verbundenen Sender (auf 24 Zeichen gekürzt). Ein selbst vergebener Name bleibt, auch wenn ein anderer Sender verbunden wird. Leert man den Namen im Bearbeiten-Dialog, folgt er wieder dem Sender.
2. **+ Nach MXL** legt einen Ausgang an, einen neuen Sender: Name, Format (Mono, Stereo, LCR, 5.1, 5.1.4, 7.1, 7.1.4, 8 ch, 16 ch oder Custom) und Kanalzahl.
3. Klicke einen **Kreuzpunkt** (den Kreis, wo sich eine Eingangsspalte oben und eine Ausgangszeile treffen), um diesen Eingangskanal auf diesen Ausgangskanal zu legen. Nochmals klicken löscht ihn.
4. Mit den **Kopfhörern** im Spalten- oder Zeilenkopf hörst du einen Kanal ab.
5. Speichere das Routing als **Szene**, um es später abzurufen.

## Begriffe

- **Eingang («Von MXL»).** Alles, was aus MXL in die Funktion kommt: ein MXL-Audio-Flow (float32, 48 kHz), den die Funktion liest. Seine Kanalzahl bestimmt der Flow.
- **Ausgang («Nach MXL»).** Alles, was die Funktion zurück nach MXL schickt: ein neuer MXL-Audio-Flow, den die Funktion schreibt und als NMOS-Sender anmeldet. Jeder Ausgang ist ein NMOS-Sender. Die Kanalzahl kann jederzeit geändert werden und geht sofort an die NMOS-Registry. Belegungen und Tags entfernter Kanäle werden gelöscht. Eine andere Kanalzahl ist ein neuer Ausgang mit neuem Flow und neuem Sender.
- **Kreuzpunkt.** Verbindet einen Eingangskanal mit einem Ausgangskanal. **Jeder Ausgangskanal hat höchstens eine Quelle.** Ein Eingangskanal kann beliebig viele Ausgangskanäle speisen. Ausgangskanäle ohne Quelle führen Stille.
- **Kein Mischen.** Kanäle werden kopiert, nie addiert. Das hält die Last klein und das Ergebnis bitgenau.
- **Fehlender Eingang.** Wird ein Eingangs-Flow nicht geliefert, führen die belegten Ausgangskanäle Stille und zeigen eine gestrichelte Lampe. Der Ausgang läuft weiter.

## Kopfzeile

| Bedienelement | Was es tut |
| --- | --- |
| **+ Von MXL / + Nach MXL** | Eingang (von MXL) oder Ausgang (nach MXL) hinzufügen |
| **Tags bearbeiten…** | Öffnet die Tag-Verwaltung für alle Ein- und Ausgänge |
| **Alle zuklappen / Alle aufklappen** | Klappt jeden Ein- und Ausgang zu oder auf |
| **Szenen** | Szene wählen und **Abrufen**. **Speichern…** legt das aktuelle Routing ab, **Löschen** entfernt die gewählte Szene (zweimal drücken). Ein Chip nennt die aktive Szene, ob UI oder API sie abgerufen hat und ob sich das Routing seither geändert hat |
| **API** | Zeigt die Adresse, die die gewählte Szene per HTTP abruft (für Sofie und andere Leitsysteme) |
| Zähler | Anzahl Eingänge, Ausgänge und belegter Ausgangskanäle |
| **Einstellungen** | Umschalt-Fade und Zurücksetzen der Demo-Daten |
| **Handbuch** | Dieses Handbuch in einem eigenen Fenster |
| **Auto / Hell / Dunkel** | Darstellung. Auto folgt dem System |
| **EN / DE** | Sprache |

## Die Matrix

- **Spalten** (oben) sind die Kanäle der Eingänge, **Von MXL**, gruppiert nach Eingang. Jeder Gruppenkopf zeigt Name, Status, Bemerkung, wie viele seiner Kanäle benutzt werden (zum Beispiel `6/8`) und die Tags. Ein fehlender Eingang ist schraffiert.
- **Zeilen** (unten) sind die Kanäle der Ausgänge, **Nach MXL**, gruppiert nach Ausgang. Die Gruppenzeile zeigt Name, Bemerkung und die Zahl der belegten Kanäle (zum Beispiel `9/16`). Der Pfeil-Knopf vor dem Ausgangsnamen klappt die Gruppe zu (ein Klick auf den Namen tut dasselbe). Ein Punkt in der Gruppenzeile zeigt, welche Eingangskanäle diesen Ausgang speisen.
- **Zuklappen**, wie im NMOS Crosspoint. Der Pfeil-Knopf im Eingangskopf (oben) oder vor dem Ausgangsnamen (links) klappt die Gruppe zu. Ein zugeklappter Ausgang blendet seine Kanalzeilen aus, Punkte zeigen, welche Eingangskanäle ihn speisen. Ein zugeklappter Eingang wird eine schmale Spalte mit senkrecht geschriebenem Namen, Punkte zeigen, welche Ausgänge er speist. **Alle zuklappen** und **Alle aufklappen** in der Kopfzeile erledigen alle Gruppen auf einmal. Der Zustand bleibt in diesem Browser erhalten.
- **Mit der Maus ziehen:** Drücke auf einen Kreuzpunkt, halte und fahre über weitere. War der erste Kreuzpunkt aus, wird jeder, über den du fährst, gesetzt. War er an, wird jeder gesetzte, über den du fährst, gelöscht. Nach unten in einer Spalte schickst du einen Eingangskanal auf viele Ausgangskanäle. Entlang einer Zeile gewinnt der letzte Kreuzpunkt, denn ein Ausgangskanal hat nur eine Quelle. Touch und Tastatur bleiben beim einfachen Umschalten.
- Über einem Kreuzpunkt werden seine Zeile und Spalte hervorgehoben.
- **Tastatur:** Tab springt in die Matrix, die Pfeiltasten bewegen zwischen den Kreuzpunkten (zugeklappte Eingänge werden übersprungen), Pos1 und Ende springen zur ersten und letzten Spalte, Leertaste oder Enter setzt oder löscht den Kreuzpunkt.

## Ein- und Ausgänge

- **Länge der Namen:** Namen von Eingängen, Ausgängen, Kanälen und Tags sind auf **24 Zeichen** begrenzt. Längere Namen in einem gespeicherten Stand werden beim Laden gekürzt. Passt ein Name nicht, wird er mit `…` abgeschnitten; der volle Name steht im Tooltip.
- **Direkt umbenennen:** Klicke auf einen Namen (Eingang, Ausgang oder Kanal) und tippe. **Enter** oder ein Klick daneben speichert, **Escape** bricht ab, ein leerer Name wird ignoriert. Zugeklappt wird nur über den Pfeil-Knopf.
- Der **Stift** öffnet den Editor: Name, Bemerkung und der Name jedes Kanals. Die Kanalzahl lässt sich nicht ändern.
- **Löschen** (rot, zweimal drücken) entfernt den Ein- oder Ausgang. Belegungen, die ihn nutzten, werden gelöscht.
- Das **x** im Ausgangskopf löscht alle Belegungen dieses Ausgangs (zweimal drücken).
- **Als neuen Ausgang kopieren…** (im Ausgangs-Editor) macht aus einem bestehenden Ausgang einen neuen: anderer Name, andere Kanalzahl und auf Wunsch mit den Belegungen. So änderst du eine Kanalzahl, denn eine andere Kanalzahl ist ein neuer Flow und ein neuer Sender.
- Das Status-Chip eines Eingangs zeigt **online** oder **fehlt**. In der Demo wechselt ein Klick den Zustand, so siehst du, wie ein fehlender Eingang aussieht.

## Bemerkungen und Tags

- Jeder Ein- und Ausgang hat eine **Bemerkung**. Sie steht unter dem Namen und als Tooltip.
- Ein **Tag** markiert eine Gruppe von Kanälen, zum Beispiel *Kommentar* oder *Hall*. **Tags sind global: ein Tag kann Kanäle beliebiger Ein- und Ausgänge enthalten.** **Tag auf einen Kanal setzen:** Klicke in den Tag-Bereich eines Kanals (rechts vom Namen in einer Ausgangszeile, oder das kleine Tag-Symbol im Kopf einer Eingangsspalte). Es öffnet sich eine Liste aller Tags, hake die Tags an, die der Kanal haben soll. **Tags bearbeiten** (Name, Bemerkung, löschen, Kanallisten) geht nur im Tag-Manager, **Tags bearbeiten…** in der Kopfzeile oder in dieser Liste.
- **Tag-Leiste** (unter der Kopfzeile): listet alle Tags mit ihrer Kanalzahl. Ein Klick auf einen Tag **filtert**: Die Matrix zeigt dann nur die Kanäle dieses Tags, auf jeder Seite (Eingänge, Ausgänge), auf der der Tag Kanäle hat. Das Zuklappen wird während des Filters ignoriert. **Alle** oder ein zweiter Klick auf den Tag beendet den Filter. Die Bemerkung des Tags steht neben der Leiste.
- Tags erscheinen als Chips in den Kanalzeilen der Ausgänge. Bei einem Eingang stehen sie hochkant neben dem Kanalnamen im Spaltenkopf (mehrere Tags sind durch Komma getrennt); ein Klick darauf öffnet die Tag-Liste. Die Bemerkung eines Tags ist sein Tooltip, der Tooltip zeigt auch, wie viele Kanäle der Tag insgesamt enthält.

## Abhören

Die **Kopfhörer** im Kanalkopf hören genau diesen Kanal ab, an einem Eingang oder an einem Ausgang. Es spielt immer nur ein Kanal. Die Leiste unten nennt ihn und stoppt ihn.

In diesem Entwurf ist der Ton ein **Testton**. Die fertige Funktion nutzt pro abgehörtem Kanal einen WebRTC-Stream (WHEP), wie der Monitor von aPlay.

## Pegelmeter

Jeder Kanal hat einen kleinen Pegelmeter (ein dünner Balken, senkrecht im Kopf einer Eingangsspalte, waagrecht in einer Ausgangszeile). Er zeigt den **Spitzenpegel**: grün ist normal, amber ist hoch, rot heisst Übersteuerung (bleibt 1,2 s), ein leerer Balken heisst kein Signal, ein gestrichelter amberfarbener Rahmen heisst, die Quelle fehlt. Der Meter eines Ausgangs zeigt den Pegel des Eingangskanals, der darauf liegt. Es gibt keine Skala, kein Peak-Hold und kein RMS oder Loudness. Im Entwurf sind die Werte simuliert.

## Quelle eines Eingangs (NMOS)

Kommt ein Eingang von einem NMOS-Receiver (zum Beispiel einem Gateway), zeigt sein Kopf, was wirklich auf diesen Receiver geschaltet ist: *Von <Sender>*, *Kein Sender verbunden* oder *Empfänger deaktiviert*. Der Tooltip nennt den Receiver (die Senke). Die Werte kommen aus IS-05 (aktive Verbindung des Receivers) und IS-04 (die `subscription` des Receivers). Eingänge, die native MXL-Flows sind, zeigen keine Zeile. **Ein neuer Eingang ohne Quell-Flow wird in der NMOS-Registry als Receiver dieser Funktion angemeldet.** Verbinde mit deinem NMOS-Controller (IS-05) einen Sender damit; im Kopf steht dann, welcher. Beim Umbenennen des Eingangs wird der Receiver umbenannt, beim Löschen verschwindet er aus der Registry. Im Entwurf wird noch nichts angemeldet, die Werte sind Demo-Daten.

**Reihenfolge von Kanalkopf und Kanalzeile:** beide haben dieselbe Reihenfolge, Meter, Nummer, Name, Tags, Hör-Knopf; in einer Eingangsspalte von oben nach unten, in einer Ausgangszeile von links nach rechts.

## Szenen

Eine Szene speichert das komplette Routing aller Ausgänge. **Abrufen** setzt es genau so: Kanäle, die die Szene nicht enthält, werden unbelegt. Ausgänge, die nach dem Speichern der Szene dazukamen, werden beim Abrufen geleert. Die Szenen bleiben in diesem Browser, bis das Backend sie speichert.

Jede Szene hat einen Namen für Menschen und einen **stabilen Schlüssel** für Maschinen. Der Schlüssel entsteht beim ersten Speichern und ändert sich nicht, wenn du die Szene umbenennst. Ein Chip in der Kopfzeile nennt die aktive Szene und wer sie abgerufen hat (**über UI** oder **über API**). Er wird amber und zeigt *geändert*, sobald das Routing von der Szene abweicht.

### Szenen-API (für Sofie und andere Leitsysteme)

Ein Leitsystem ruft eine Szene mit einem HTTP-Aufruf ab, so lassen sich dieselben Szenen aus einem Sofie-Rundown setzen. Die **API**-Taste zeigt die Adresse der gewählten Szene:

```
POST http://<host>:<port>/api/v1/scenes/<key>/recall
```

Der Entwurf der ganzen API steht in `docs/api.md`. **Die Demo hat keinen Server.** Im Dialog führt **API-Aufruf simulieren (Demo)** denselben Abruf aus wie später der Server, in der Browser-Konsole geht das auch mit `mxlCross.recall('<key>')`. Danach zeigt der Chip *über API*.

## Einstellungen

**Umschalt-Fade** (0 bis 5 ms) ist die Überblendung, wenn ein Kreuzpunkt wechselt. 0 ist hartes Umschalten an der Commit-Grenze. Der Wert wird für später gespeichert, der Entwurf hat keine Audio-Engine.

## Darstellung und Sprache

**Auto** folgt der Systemeinstellung, **Hell** und **Dunkel** legen sie fest. Die Wahl bleibt in diesem Browser erhalten und gilt auch für dieses Handbuch. Die Sprache schaltet die ganze Seite um.

## Was es noch nicht gibt

- Das Backend: MXL-Flows, der Audio-Thread, NMOS IS-04 und IS-05, die Channel-Mapping-API (IS-08) und die HTTP-API mit dem Szenen-Abruf.
- Das echte WebRTC-Abhören.
- Die echte Signalerkennung.
- Gemeinsame Szenen und Zustand auf dem Server.

## Registry, CPU und Tag-Filter

- Der Chip **NMOS-Registry** im Kopf zeigt, wann die letzte Änderung gesendet wurde (Hover: Protokoll). Anlegen, Umbenennen, Bemerkung, Kanalnamen, Kanalzahl und Löschen gehen sofort an die Registry.
- Der Chip **CPU** zeigt die Auslastung der Funktion (Demo: simuliert).
- In der Tag-Leiste können **mehrere Tags** gewählt werden; die Matrix zeigt die Vereinigung. **Alle** hebt die Auswahl auf.

## Demo und Backend

Wird die Seite von der Funktion selbst ausgeliefert, arbeitet sie mit dem echten Zustand: Jede Änderung wird auf dem Server gespeichert, und Änderungen anderer Clients (Szenen-Aufruf per API, ein zweiter Browser) erscheinen sofort. An anderer Stelle geöffnet (Datei, Vorschau) ist es eine Demo mit Testdaten in diesem Browser. In beiden Fällen sind Pegel und Hören noch simuliert, bis die MXL-Anbindung getestet ist.

## Latenz

Die Kopfzeile zeigt die aktuelle Verzögerung als Bereich (ein bis zwei Blöcke, z. B. «Delay 5–10 ms»). Sie folgt der Blockgrösse der laufenden Engine.

Die Matrix verzögert das Audio im Schnitt um etwa **6 ms** (gemessen mit echtem libmxl: Blöcke zu 240 Samples, Quelle schreibt in Echtzeit, normales Scheduling, 2 Kerne, ohne Last).

| Messwert | Min | Mittel | Max |
| --- | --- | --- | --- |
| Von der Matrix hinzugefügt (Eingangs- bis Ausgangs-Head) | 240 Samples (5,0 ms) | 288 Samples (6,0 ms) | 480 Samples (10,0 ms) |

- Die Verzögerung kommt von der Blockgrösse (`MXL_COMMIT_SAMPLES`, Standard 240 Samples = 5 ms) plus dem Abstand `MXL_LATENCY_SAMPLES`, mit dem gelesen wird. Kleinere Blöcke senken sie und kosten CPU.
- Nicht enthalten: die Verzögerung des Senders vor der Matrix und des Empfängers danach.
- Noch nicht gemessen: unter Last, mit `SCHED_FIFO` auf der Plattform, auf echter Hardware. Die 6 ms gelten für ein ruhiges Testsystem, bis der Plattformtest sie bestätigt.
- Pro Einstellung fest: Alle geroutete Kanäle haben dieselbe Verzögerung und bleiben untereinander in Phase.
