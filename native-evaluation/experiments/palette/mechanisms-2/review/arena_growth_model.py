#!/usr/bin/env python3
"""Independent interval-fit model; no renderer, GPU, assets, or dependencies.

A True unit denotes space available to a contiguous allocation. A page grows
by appending available units, leaving every existing unit unchanged. We
consider only requests that cannot already be served by the old page.
"""


def max_free_run(units):
    longest = run = 0
    for available in units:
        run = run + 1 if available else 0
        longest = max(longest, run)
    return longest


def trailing_free_run(units):
    run = 0
    for available in reversed(units):
        if not available:
            break
        run += 1
    return run


def can_fit_after_growth(old_tail, increment, request):
    # Precondition: no old contiguous free run could satisfy the request.
    return old_tail + increment >= request


def exhaust_small_states():
    cases = fits = cannot_fit = 0
    for capacity in range(1, 13):
        for occupancy in range(1 << capacity):
            before = [(occupancy >> i) & 1 for i in range(capacity)]
            longest_before = max_free_run(before)
            tail = trailing_free_run(before)
            for grown in range(capacity + 1, 17):
                added = grown - capacity
                longest_after = max_free_run(before + [1] * added)
                for request in range(longest_before + 1, 21):
                    predicted = can_fit_after_growth(tail, added, request)
                    reference = longest_after >= request
                    assert predicted == reference, (
                        capacity, occupancy, grown, request, predicted, reference
                    )
                    cases += 1
                    fits += predicted
                    cannot_fit += not predicted
    assert (cases, fits, cannot_fit) == (701607, 72031, 629576)
    print(f"exhaustive cases={cases}; fit={fits}; cannot_fit={cannot_fit}; mismatches=0")


def constructed_examples():
    # Units of 0.5 MiB; chosen abstract capacities, not actual device data.
    current = 48
    ceiling = 64
    request = 20
    # Model three separated holes of sizes 6, 5 and 1. Last hole is the tail.
    before = [0] * 48
    before[3:9] = [1] * 6
    before[30:35] = [1] * 5
    before[-1:] = [1]
    tail = trailing_free_run(before)
    increment = ceiling - current

    assert max_free_run(before) < request
    assert max_free_run(before + [1] * increment) == 17
    # A ceiling-equals-grown rule would attempt a growth, despite the new
    # page layout's largest contiguous hole being only 17 units.
    assert not can_fit_after_growth(tail, increment, request)
    print("constructed no-fit example (MiB): old=24, ceiling=32, request=10, "
          "old_tail=0.5, appended=8, post_growth_max_run=8.5")

    # If the old tail is exactly 2 MiB, the old tail plus growth *does* fit.
    before = [0] * 48
    before[-4:] = [1] * 4
    tail = trailing_free_run(before)
    assert max_free_run(before) < request
    assert max_free_run(before + [1] * increment) == request
    assert can_fit_after_growth(tail, increment, request)
    print("constructed exact-fit example (MiB): old=24, ceiling=32, request=10, "
          "old_tail=2, appended=8, post_growth_max_run=10")


if __name__ == "__main__":
    exhaust_small_states()
    constructed_examples()
    print("Model checks only contiguous fit, not GPU allocation, residency, "
          "frame latency, later fragmentation, or workload frequency.")
