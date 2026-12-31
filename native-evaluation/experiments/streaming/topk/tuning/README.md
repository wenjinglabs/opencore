# Buffer factors 2 / 4 / 8: exploratory sensitivity only

A supplemental seven-round test on Linux CPU 7 with the same compiler and
unmodified benchmark probe as V1. Round order alternates original/2/4/8 and
8/4/2/original. Factors of 4 and 8 are isolated substitutions in the V1
helper; **they are not reviewed engine patches**. Every factor first passes
the same 10,800 full-sort oracle comparisons. Raw timing pairs and summaries
are here. See the V1 README for limits; host noise affects magnitudes.

16384 random mesh candidates and room 32: base 786432 B; factors 2, 4 and 8
used 3072, 6144 and 12288 B and decreased paired median selection CPU by
78.0%, 77.99% and 66.81% respectively. In farthest-first order those same
factors cost +105.88%, +56.41% and +71.75% over baseline. Increasing the
constant mitigated but did not eliminate the regression, and spent more
memory; there is no universal knee or rationale to turn V1 on by default.
Power, full-frame tail, Android heat and real traces remain unmeasured.

    python3 run_factors.py /path/to/upstream/bounded.rs /path/to/patched/V1/bounded.rs ../probe.rs /tmp/factor-results --rustc /path/to/rustc --cpu 7
