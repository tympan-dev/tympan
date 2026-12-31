# Palette: separation in order, references, and what an optimiser finds

## Today's default series order, light theme: least distance among the first k series

| first k | series | normal | protan | deutan | tritan | grey (ΔL×100) |
|---|---|---|---|---|---|---|
| 2 | blue, red | 36.5 | 29.6 | 30.1 | 34.7 | 4.3 |
| 3 | blue, red, cyan | 17.4 | 16.9 | 13.9 | 5.3 | 1.9 |
| 4 | blue, red, cyan, orange | 15.4 | 16.0 | 13.4 | 5.3 | 1.9 |
| 5 | blue, red, cyan, orange, jade | 10.4 | 10.2 | 9.9 | 5.3 | 1.9 |
| 6 | blue, red, cyan, orange, jade, iris | 10.4 | 10.2 | 8.2 | 5.3 | 1.9 |
| 7 | blue, red, cyan, orange, jade, iris, pink | 10.4 | 8.9 | 5.0 | 5.3 | 1.6 |
| 8 | blue, red, cyan, orange, jade, iris, pink, green | 10.4 | 5.7 | 5.0 | 5.3 | 0.9 |
all 8 + slate: {'normal': 9.9, 'protan': 4.7, 'deutan': 5.0, 'tritan': 5.3, 'grey': 0.8}

## Reference palettes (public colour values), same measure

| Palette | normal | protan | deutan | tritan | grey | |
|---|---|---|---|---|---|---|
| Okabe-Ito (7, no black) | 15.6 | 9.6 | 7.6 | 8.5 | 0.2 | least contrast on white 1.32 |
| Tableau 10 (first 8) | 12.8 | 1.6 | 0.7 | 6.4 | 0.4 | least contrast on white 1.61 |
| IBM Carbon categorical (first 8, light) | 14.1 | 4.1 | 6.3 | 6.9 | 0.3 | least contrast on white 3.33 |
| Observable 10 (first 8) | 11.3 | 5.9 | 2.0 | 4.6 | 1.0 | least contrast on white 1.91 |

## Search for the best separable set under the same rules

Simulated annealing over OKLCH, 3 seeds of 5,000 steps. Rules: every colour at least the stated contrast on white, chroma at least 0.085, slate kept as a ninth colour. The colours found are not pretty; the point is the ceiling.

```
Best found, 6 hues + slate, contrast on white >= 3.0:1 -> least distance over all four kinds of vision 9.8; {'normal': 10.2, 'protan': 10.4, 'deutan': 10.0, 'tritan': 9.8, 'grey': 1.1}
   #876b04 #8c9759 #3e4c02 #027fc5 #0d98fe #760158  L= [0.54, 0.65, 0.39, 0.57, 0.67, 0.38]

Best found, 8 hues + slate, contrast on white >= 3.0:1 -> least distance over all four kinds of vision 8.9; {'normal': 9.4, 'protan': 8.9, 'deutan': 9.1, 'tritan': 8.9, 'grey': 1.4}
   #af6e4a #db7e00 #4f4f01 #017bc5 #0290fb #013f8a #4c12f1 #810150  L= [0.6, 0.68, 0.41, 0.57, 0.65, 0.38, 0.47, 0.4]

Best found, 6 hues + slate, contrast on white >= 2.0:1 -> least distance over all four kinds of vision 14.4; {'normal': 16.6, 'protan': 15.1, 'deutan': 16.2, 'tritan': 14.4, 'grey': 0.9}
   #84011d #de1100 #ff9926 #5682ff #a7b1ff #6a00a8  L= [0.39, 0.57, 0.77, 0.64, 0.78, 0.42]

Best found, 8 hues + slate, contrast on white >= 2.0:1 -> least distance over all four kinds of vision 8.1; {'normal': 13.1, 'protan': 8.4, 'deutan': 8.1, 'tritan': 8.1, 'grey': 1.0}
   #960041 #cd7d02 #7e5e24 #05bdb7 #008cd5 #c598ff #9b02c4 #ec38d9  L= [0.43, 0.66, 0.5, 0.72, 0.61, 0.76, 0.51, 0.67]
```

## The four kits of this study, light theme, 8 hues and slate

| Kit | normal | protan | deutan | tritan | cyan to slate | least WCAG contrast of a line on paper |
|---|---|---|---|---|---|---|
| today | 9.9 | 4.9 | 5.1 | 5.3 | 9.9 | 3.02 |
| A Register (slate made greyer, nothing else) | 10.4 | 5.8 | 5.2 | 5.3 | 12.1 | 3.02 |
| B Broadsheet (muted hues, untuned) | 6.1 | 0.8 | 0.4 | 3.4 | 10.9 | 3.79 |
| C Plate (today's hues, neutral grey) | 10.4 | 4.1 | 5.2 | 5.3 | 17.3 | 3.02 |
