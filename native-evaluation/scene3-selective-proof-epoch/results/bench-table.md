| CPU | Route | Actual workload | Thread CPU group median/P90 | Wall group median/P90 | Per-operation wall P95 B/A |
|---:|---|---|---:|---:|---:|
| 1 | ro | proof-far | 1.061 / 2.059 | 1.031 / 1.706 | 1.181 |
| 1 | ro | draw-far-diag | 0.990 / 1.586 | 0.948 / 1.954 | 1.564 |
| 1 | ro | draw-warm-cache | 1.117 / 1.500 | 0.954 / 1.450 | 0.787 |
| 1 | ed | draw-warm-cache | 0.864 / 1.269 | 0.823 / 1.039 | 0.844 |
| 1 | ed | proof-edit | 0.311 / 0.439 | 0.316 / 0.424 | 0.556 |
| 1 | ed | draw-edit-cache | 0.729 / 0.840 | 0.749 / 0.852 | 0.719 |
| 1 | ed | draw-edit-diag | 0.778 / 1.509 | 0.789 / 1.735 | 1.213 |
| 8 | ro | proof-far | 0.872 / 1.707 | 0.901 / 1.937 | 0.693 |
| 8 | ro | draw-far-diag | 0.826 / 2.125 | 0.827 / 2.686 | 0.857 |
| 8 | ro | draw-warm-cache | 0.892 / 2.059 | 0.954 / 1.711 | 0.745 |
| 8 | ed | draw-warm-cache | 1.225 / 1.827 | 1.029 / 1.549 | 0.721 |
| 8 | ed | proof-edit | 0.323 / 0.358 | 0.312 / 0.529 | 0.366 |
| 8 | ed | draw-edit-cache | 0.584 / 1.510 | 0.609 / 1.192 | 0.748 |
| 8 | ed | draw-edit-diag | 0.670 / 0.838 | 0.702 / 0.981 | 0.682 |
