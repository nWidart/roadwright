# Belgian road law: the official texts

These are the texts the game is checked against. Read
[`../road-code.md`](../road-code.md) for the rules a driving game needs,
sorted by topic, and for how the game measures up to them. Read
[`../road-rules.md`](../road-rules.md) for the first, rule-by-rule plan
that brought the sim in line.

## Which text is in force

- Currently in force: the Royal Decree of 1 December 1975, the Code de
  la route (Wegcode). It holds the rules, the signs and the road markings
  in one text; the signs are not in a separate annex. Its speed limits
  differ by region, and the text gives each region's version side by
  side (art. 11).
- Planned for 1 January 2028: four texts together replace it.
  - The federal Code de la voie publique (Code van de openbare weg),
    Royal Decree of 3 June 2024: the rules, the signs (art. 63 to 72, and
    two annexes at the end of the same text) and the markings.
  - One text per region for what the regions now decide, above all the
    speed limits: Brussels (29 August 2024), Flanders (19 July 2024) and
    Wallonia (17 July 2025).
- Most signs of the 1975 code stay valid until 1 January 2045, so roads
  will show old and new signs side by side for years.

The new code was first due on 1 September 2026, then on 1 June 2027. On
9 December 2026 the ministers [announced a move to 1 January 2028](https://www.codedelaroute.be/fr/nieuws/entree-en-vigueur-du-code-de-la-voie-publique-reportee-au-1er-janvier-2028~rwhv37f9tm).
The dates in this index and the file headers follow that announcement.
Article 86 in the copied federal decree still says 1 June 2027. Check the
published decrees again before switching rules or relying on a sign deadline.

## The files

| File | Text | Language | In force |
|---|---|---|---|
| [1975-code-de-la-route.fr.md](1975-code-de-la-route.fr.md) | Royal Decree of 1 December 1975, consolidated | French | Yes, until 31 Dec 2027 |
| [1975-wegcode.nl.md](1975-wegcode.nl.md) | The same, in Dutch | Dutch | Yes, until 31 Dec 2027 |
| [2024-code-de-la-voie-publique.fr.md](2024-code-de-la-voie-publique.fr.md) | Royal Decree of 3 June 2024 | French | From 1 Jan 2028 |
| [2024-code-van-de-openbare-weg.nl.md](2024-code-van-de-openbare-weg.nl.md) | The same, in Dutch | Dutch | From 1 Jan 2028 |
| [2024-brussels-code.fr.md](2024-brussels-code.fr.md) | Brussels Code de la voie publique, 29 August 2024 | French | From 1 Jan 2028 |
| [2024-flanders-verkeersreglement.nl.md](2024-flanders-verkeersreglement.nl.md) | Vlaams verkeersreglement, 19 July 2024 | Dutch | From 1 Jan 2028 |
| [2025-wallonia-code.fr.md](2025-wallonia-code.fr.md) | Walloon rules of the Code de la voie publique, 17 July 2025 | French | From 1 Jan 2028 |

Each article sits under a heading with its number, so a search for
"Article 12." (1975 code) or "Art. 11." (new codes) finds it.

## Where they come from

All seven were copied on 2026-12-11, each from one page:

- 1975 code, French:
  <https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu>
- 1975 code, Dutch:
  <https://www.wegcode.be/nl/regelgeving/1975120109~hra8v386pu>
- New federal code, French:
  <https://www.codedelaroute.be/fr/reglementation/2024005817~0mocswfbry>
- New federal code, Dutch:
  <https://www.wegcode.be/nl/regelgeving/2024005817~0mocswfbry>
- Brussels:
  <https://www.codedelaroute.be/fr/reglementation/2024008436~t0vfqfwzff>
- Flanders:
  <https://www.wegcode.be/nl/regelgeving/2024008489~uukwjmez0p>
- Wallonia:
  <https://www.codedelaroute.be/fr/reglementation/2025006266~ojj3oea4wd>

Each page said it was last updated on 9 December 2026.

codedelaroute.be and wegcode.be are run by Vias institute, the Belgian
road safety institute, and keep the consolidated texts with every change
worked in. Their `robots.txt` allows these pages and asks for 10 seconds
between fetches, which was kept. Justel, the federal database of
consolidated law (ejustice.just.fgov.be), asks robots not to fetch its
law pages, so nothing was taken from it. The texts there are the same
decrees, and anyone checking a doubtful point by hand should read the
official version in the Moniteur belge / Belgisch Staatsblad.

The Ministerial Decree of 11 October 1976 on where and how signs are put
up is not copied here. It matters to the road authority in
`sim/src/authority.rs`; `road-rules.md` links to it.

## How they were made

From each page only the law text was kept: the articles, their headings
and the tables of signs. The site's own notes (the boxes such as "see
also" or "read these words as") were left out, as they are the editor's
and not the law. Sign pictures are shown by their code, such as B1 or
[F5]: where the text already names the sign, the picture was dropped. A
table becomes a list, one row to a line. Nothing else was changed, so a
word that looks wrong may be wrong in the original too.

## Licence

Belgian law gives no copyright to official acts of the authorities (Code
of Economic Law, art. XI.172, §2), so the decrees themselves are free to
copy. The layout, the notes and the pictures on the two sites belong to
Vias institute, and none of those were kept. The copies here are for
checking the game against; for anything that matters, use the official
publication.
