#!/usr/bin/env python3
"""Compare full mixed captures from one paired build, excluding trials 1–3."""
import argparse
import json
from pathlib import Path

from scheduler_bench import sha256
from scheduler_timer import analyze


def read_capture(directory, manifest, policy):
    metadata = json.loads((directory / 'results.json').read_text())
    if (not metadata['mixed'] or metadata['repetitions'] != 1 or
            metadata['iso_sha256'] != manifest['sha256'][policy + '.iso']):
        raise ValueError(f'{policy}: unexpected build or mode')
    reports = {}
    for result in metadata['results']:
        cpus = result['cpus']
        serial = directory / Path(result['serial_file']).name
        if (not result['guest_report_complete'] or cpus in reports or
                sha256(serial) != result['serial_sha256']):
            raise ValueError(f'{policy}: incomplete, duplicate or changed capture')
        report = analyze(serial.read_text(errors='replace'), mixed=True, cpus=cpus)
        if report['policy'] != policy:
            raise ValueError('boot policy mismatch')
        reports[cpus] = report['post_startup']
    if set(reports) != set(metadata['cpus']) or not reports:
        raise ValueError('missing topology')
    return metadata, reports


def compare(reference, candidate):
    if reference['nice'] != candidate['nice'] or reference['runs'] != candidate['runs']:
        raise ValueError('unmatched cohorts')
    if reference['timer_resolution_ns'] != candidate['timer_resolution_ns']:
        raise ValueError('different timer resolutions')
    metrics = ['ops_per_second', 'context_switches', 'peak_heap_bytes', 'max_timer_rpc_ns',
               'trace_max_timer_rpc_ns']
    return dict(rr=reference, eevdf=candidate,
                delta_vs_rr_pct={metric: 100 * (candidate[metric] / reference[metric] - 1)
                                 if reference[metric] and candidate[metric] else None
                                 for metric in metrics},
                share_change_pp=[after - before for before, after in
                                 zip(reference['cpu_share_pct'], candidate['cpu_share_pct'])])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', type=Path, required=True)
    parser.add_argument('--rr', type=Path, required=True)
    parser.add_argument('--eevdf', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads((args.build / 'manifest.json').read_text())
    baseline, rr = read_capture(args.rr, manifest, 'rr')
    candidate, eevdf = read_capture(args.eevdf, manifest, 'eevdf')
    for field in ('cpus', 'accelerator', 'cpu_model', 'memory', 'qemu_version', 'audio',
                  'qemu_host_cpu', 'host_affinity', 'host_sched_observer', 'seed'):
        if baseline[field] != candidate[field]:
            raise ValueError(f'unmatched {field}')
    summary = {cpus: {group: compare(rr[cpus][group], eevdf[cpus][group])
                      for group in ('equal', 'mixed')} for cpus in sorted(rr)}
    args.output.write_text(json.dumps(summary, indent=2) + '\n')
    for cpus, groups in summary.items():
        for group, values in groups.items():
            change = values['delta_vs_rr_pct']['ops_per_second']
            print(f'{cpus} CPUs {group}: valid=True throughput Delta vs RR={change:+.2f}%')


if __name__ == '__main__':
    main()
