"""Read counts from a paused disposable guest with matching symbols and layouts."""

import re
import struct
import subprocess
import time


def number(data, offset=0, size=8):
    return int.from_bytes(data[offset:offset + size], "little")


class Census:
    def __init__(self, guest, symbols, layout):
        self.guest = guest
        self.layout = layout.read_text()
        names = ("sched9SCHEDULER", "telemetry9TELEMETRY", "pmm12TOTAL_FRAMES.0",
                 "fd_table20SERVICE_DESCRIPTIONS", "capability10CAP_BROKER", "vfs_n1j_test4TEST")
        optional = ("address_space14REGION_LEDGERS", "pmm11FREE_FRAMES.0")
        self.symbol = {}
        for line in subprocess.check_output(["nm", "-n", symbols], text=True).splitlines():
            parts = line.split()
            if len(parts) == 3:
                for name in names + optional:
                    if parts[2].endswith(name):
                        self.symbol[name] = int(parts[0], 16)
        assert set(names) <= self.symbol.keys()

    def fields(self, name):
        definition = self.layout.split(f"type: `{name}`: ", 1)[1].split("print-type-size type: ", 1)[0]
        fields = {}
        offset = 0
        for field, size in re.findall(r"(?:field `.([\w]+)`|padding): (\d+) bytes?", definition):
            if field:
                fields[field] = offset
            offset += int(size)
        size = int(definition.split()[0])
        assert offset == size, (name, offset, size)
        return fields, size

    def read(self, address, count, *, physical=False):
        assert count >= 0
        if count == 0:
            return b""
        scratch = (self.guest.directory / "census.scratch").resolve()
        try:
            self.guest.qmp("pmemsave" if physical else "memsave", val=address,
                           size=count, filename=str(scratch))
            data = scratch.read_bytes()
            assert len(data) == count
            return data
        finally:
            scratch.unlink(missing_ok=True)

    @staticmethod
    def vector(data, offset=0):
        capacity, pointer, length = struct.unpack_from("<3Q", data, offset)
        assert length <= capacity < 1_000_000
        assert not length or pointer >> 48 == 0xffff
        return pointer, length

    def tasks(self, *, audio_memory=False):
        fields, size = self.fields("process::Process")
        if audio_memory:
            address_fields, _ = self.fields("process::address_space::AddressSpace")
        sched_fields, _ = self.fields("sched::Scheduler")
        address = self.symbol["sched9SCHEDULER"] + 64 + sched_fields["processes"]
        pointer, length = self.vector(self.read(address, 24))
        rows = {}
        data = self.read(pointer, length * size)
        for index in range(length):
            row = data[index * size:(index + 1) * size]
            pid = number(row, fields["pid"])
            root = number(row, fields["address_space"] + 32)
            if not pid or not root:
                continue
            start = fields["name"]
            name = row[start:start + 32].split(b"\0", 1)[0].decode()
            rows[pid] = {"name": name,
                         "address_space_root": root,
                         "cpu_runtime_ns": number(row, fields["cpu_runtime_ns"]),
                         "ipc_calls_generation": number(row, fields["ipc_call_generation"]),
                         "ipc_receive_generation": number(row, fields["ipc_recv_generation"])}
            if "wake_audit" in fields:
                rows[pid]["wake_audit"] = list(struct.unpack_from("<4Q", row, fields["wake_audit"]))
            if audio_memory:
                offset = fields["address_space"] + address_fields["identity"]
                rows[pid]["vm_identity"] = row[offset:offset + 16].hex()
                rows[pid]["vm_borrower"] = bool(row[fields["address_space"] + address_fields["borrower"]])
        return rows

    def audio_memory(self, tasks):
        slot_fields, slot_size = self.fields("process::address_space::LedgerSlot")
        ledger_fields, _ = self.fields("process::region::RegionLedger")
        record_fields, record_size = self.fields("process::region::StoredRegion")
        address = self.symbol["address_space14REGION_LEDGERS"] + 8
        slots = self.read(address, slot_size * 64)
        kinds = ("anonymous", "brk", "stack", "stack_guard", "elf", "shm", "framebuffer",
                 "telemetry", "boot_shared", "internal", "locked_anonymous")
        selected = {task["address_space_root"]: task for task in tasks.values()
                    if not task["vm_borrower"]
                    and task["name"] in ("melody-mina", "audiod", "vfs_server", "sunlight-display")}
        totals = {"pmm_free_bytes": 4096 * number(self.read(self.symbol["pmm11FREE_FRAMES.0"], 8)),
                  "spaces": []}
        for root, task in selected.items():
            ident = bytes.fromhex(task["vm_identity"])
            ledger = None
            for offset in range(0, len(slots), slot_size):
                start = offset + slot_fields["identity"]
                if ident == slots[start:start + 16]:
                    assert ledger is None
                    ledger = slots[offset + slot_fields["ledger"]:offset + slot_size]
            assert ledger is not None, task
            pointer, count = self.vector(ledger, ledger_fields["records"])
            count = min(count, number(ledger, ledger_fields["len"]))
            records = self.read(pointer, count * record_size)
            ranges = []
            for offset in range(0, len(records), record_size):
                start = number(records, offset + record_fields["start_and_protection"]) & ~4095
                end_kind = number(records, offset + record_fields["end_and_policy_kind"])
                end = end_kind & ~4095
                assert 0 < start < end
                ranges.append((start, end, kinds[(end_kind >> 8) & 15]))
            cache = {}
            def resident(virtual):
                table = root
                for shift in (39, 30, 21, 12):
                    if table not in cache:
                        cache[table] = self.read(table, 4096, physical=True)
                    flags = number(cache[table], ((virtual >> shift) & 511) * 8)
                    if flags & 5 != 5:
                        return None
                    table = flags & 0x000ffffffffff000
                    if shift in (30, 21) and flags & 128:
                        return (table & - (1 << shift)) | (virtual & ((1 << shift) - 1))
                return table
            by_kind = {}
            frames = {}
            for start, end, kind in ranges:
                by_kind[kind] = by_kind.get(kind, 0) + end - start
                backing = frames.setdefault(kind, set())
                for virtual in range(start, end, 4096):
                    frame = resident(virtual)
                    if frame is not None:
                        backing.add(frame)
            totals["spaces"].append({"name": task["name"], "root": root,
                                     "virtual_bytes_by_kind": by_kind,
                                     "resident_bytes_by_kind": {kind: len(values) * 4096
                                                                 for kind, values in frames.items()}})
        return totals

    def telemetry(self):
        fields, size = self.fields("telemetry::TelemetryPage")
        data = self.read(self.symbol["telemetry9TELEMETRY"], size)
        assert number(data) == 0x53554e4c54494d45, data[:16].hex()
        generation = number(data, fields["sequence"], 4)
        assert generation != 0 and generation % 2 == 0
        cores = number(data, fields["core_count"], 4)
        assert 0 < cores <= 64
        counter_fields, stride = self.fields("sunlight_ipc::cpu_accounting::CpuCounters")
        counters = [
            {field: number(data, fields["cpu_counters"] + index * stride + offset)
             for field, offset in counter_fields.items()}
            for index in range(cores)
        ]
        memory_fields, _ = self.fields("memory::accounting::PhysicalMemoryAccountingSnapshotV1")
        memory = {field: number(data, fields["mem_acct"] + offset)
                  for field, offset in memory_fields.items() if field.endswith("_bytes")
                  and field != "conservation_delta_bytes"}
        return {"telemetry_sample_ns": number(data, fields["sample_time_ns"]),
                "cores": counters, "memory": memory}

    def resources(self):
        desc = self.symbol["fd_table20SERVICE_DESCRIPTIONS"] + 8
        pointer, length = self.vector(self.read(desc, 24))
        data = self.read(pointer, length * 32)
        tags = [number(data, offset) for offset in range(0, len(data), 32)]
        assert set(tags) <= {0, 1}, tags
        refs = [number(data, offset + 24) for offset in range(0, len(data), 32)
                if number(data, offset) == 1]
        assert all(refs)

        cap_fields, size = self.fields("capability::CapabilityBroker")
        caps = self.read(self.symbol["capability10CAP_BROKER"] + 8, size)
        tables = ("endpoints", "capabilities", "shared_regions", "vfs_caps",
                  "auth_session_grants", "account_grants")

        parents_address = self.symbol["vfs_n1j_test4TEST"] + 8
        pointer, count = self.vector(self.read(parents_address, 24))
        assert 0 < count <= 2
        parent_fields, stride = self.fields("vfs_n1j_test::Qualification")
        probe_fields, _ = self.fields("vfs_n1i_test::Probe")
        lease_fields, _ = self.fields("device_lease::State")
        device_fields, _ = self.fields("sunlight_virtio::VirtioBlk")
        request_fields, _ = self.fields("sunlight_block::quiesce::MappingRecord")
        data = self.read(pointer, count * stride)
        parents = {}
        for index in range(count):
            row = data[index * stride:(index + 1) * stride]
            dev = row[parent_fields["probe"]:]
            queue_pages, bounce = (number(row, parent_fields[field]) for field in ("queue", "bounce"))
            active = number(dev, device_fields["avail_idx"], 2)
            used = number(dev, device_fields["last_used_idx"], 2)
            outstanding = (active - used) % 65536
            assert 0 <= outstanding <= 1
            mapping = dev[device_fields["mapping"]:]
            assert number(mapping) == 1, mapping[:8].hex()
            users = number(mapping, 8 + request_fields["users"], 4)
            assert 0 <= users <= 1
            queue_size = number(dev, device_fields["queue_size"], 2)
            assert queue_size in (128, 256, 512) and queue_pages and bounce
            request_header = self.read(number(dev, device_fields["req_virt"]), 16)
            operation = number(request_header, 0, 4)
            assert not outstanding or operation in (0, 1, 4)
            descriptors = []
            if outstanding:
                available = number(dev, device_fields["avail_virt"])
                head = number(self.read(available + 4 + ((active - 1) % queue_size) * 2, 2), 0, 2)
                table = number(dev, device_fields["desc_virt"])
                while True:
                    assert head < queue_size and head not in descriptors and len(descriptors) < 3
                    descriptors.append(head)
                    address, size, flags, head = struct.unpack("<QIHH", self.read(table + head * 16, 16))
                    assert bounce <= address < address + size <= bounce + 4096
                    if not flags & 1:
                        break
                assert len(descriptors) == (2 if operation == 4 else 3)
            phase = number(dev, probe_fields["authority"] + 8 + lease_fields["phase"], 1)
            assert phase <= 5
            used_index = number(self.read(number(dev, device_fields["used_virt"]), 4), 2, 2)
            parents[hex(queue_pages)] = {
                "outstanding": outstanding, "mapping_users": users, "queue_slots": queue_size,
                "descriptors_owned": len(descriptors), "descriptor_chain_indices": descriptors,
                "queue_bytes": 16384, "bounce_bytes": 4096, "bounce_phys": hex(bounce),
                "last_request_type": operation, "last_request_lba": number(request_header, 8),
                "driver_used_index": used,
                "device_used_index": used_index,
                "unretired_used_entries": (used_index - used) % 65536,
                "lease_phase": ("vacant", "active", "quiescing", "flushing", "synchronized", "fenced")[phase],
            }
        return {"service_descriptions": len(refs), "service_description_refs": sum(refs),
                "broker_entries": {table: self.vector(caps, cap_fields[table])[1] for table in tables},
                "parents_by_queue_address": parents}

    def sample(self, *, tasks=False, telemetry=False, resources=False, audio_memory=False):
        self.guest.qmp("stop")
        try:
            result = {"host_monotonic_ns": time.monotonic_ns()}
            if tasks:
                result["tasks"] = self.tasks(audio_memory=audio_memory)
            if audio_memory:
                result["audio_memory"] = self.audio_memory(result["tasks"])
            if telemetry:
                result["telemetry"] = self.telemetry()
            if resources:
                result["resources"] = self.resources()
            return result
        finally:
            self.guest.qmp("cont")
