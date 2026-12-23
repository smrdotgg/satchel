#!/usr/bin/env python3
"""Makes src/view/fonts/Inter-Tabular.ttf from Inter-Regular.ttf: the same font, with its equal-width
figures as the ones a digit gets. `ui` can't ask a font for a feature ("tnum") on Linux or Windows,
and columns of sizes and dates need digits that line up.

    pip install fonttools && scripts/tabular.py
"""
import pathlib
from fontTools.ttLib import TTFont

here = pathlib.Path(__file__).resolve().parent.parent / "src" / "view" / "fonts"
font = TTFont(here / "Inter-Regular.ttf", recalcTimestamp=False)
gsub = font["GSUB"].table
swap = {}
for rec in gsub.FeatureList.FeatureRecord:
    if rec.FeatureTag == "tnum":
        for ix in rec.Feature.LookupListIndex:
            for sub in gsub.LookupList.Lookup[ix].SubTable:
                swap.update(getattr(sub, "ExtSubTable", sub).mapping)
for table in font["cmap"].tables:
    table.cmap = {code: swap.get(name, name) for code, name in table.cmap.items()}
for rec in font["name"].names:
    if rec.nameID in (1, 3, 4, 6, 16):
        rec.string = str(rec).replace("Inter", "Inter Tabular" if rec.nameID != 6 else "InterTabular")
font.save(here / "Inter-Tabular.ttf")
