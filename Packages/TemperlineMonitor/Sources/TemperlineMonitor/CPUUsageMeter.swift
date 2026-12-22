// SPDX-License-Identifier: AGPL-3.0-only
import Darwin

struct CPUUsageMeter {
    private var previous: CPUTicks?

    init() {
        previous = CPUTicks.current()
    }

    mutating func percent() -> Double? {
        guard let current = CPUTicks.current() else { return nil }
        let baseline = previous
        previous = current
        return baseline.flatMap { current.busyPercent(since: $0) }
    }
}

struct CPUTicks: Equatable {
    let busy: UInt32
    let idle: UInt32

    static func current() -> CPUTicks? {
        var processorCount: natural_t = 0
        var info: processor_info_array_t? = nil
        var infoCount: mach_msg_type_number_t = 0
        let result = host_processor_info(
            mach_host_self(), PROCESSOR_CPU_LOAD_INFO, &processorCount, &info, &infoCount
        )
        guard result == KERN_SUCCESS, let info else { return nil }
        defer { release(info, count: infoCount) }
        return tally(info, processors: Int(processorCount))
    }

    func busyPercent(since earlier: CPUTicks) -> Double? {
        let busyDelta = busy &- earlier.busy
        let idleDelta = idle &- earlier.idle
        let total = UInt64(busyDelta) + UInt64(idleDelta)
        guard total > 0 else { return nil }
        return Double(busyDelta) * 100 / Double(total)
    }

    private static func tally(_ info: processor_info_array_t, processors: Int) -> CPUTicks {
        let stride = Int(CPU_STATE_MAX)
        var busy: UInt32 = 0
        var idle: UInt32 = 0
        for processor in 0..<processors {
            let base = processor * stride
            busy &+= ticks(info, base + Int(CPU_STATE_USER))
            busy &+= ticks(info, base + Int(CPU_STATE_SYSTEM))
            busy &+= ticks(info, base + Int(CPU_STATE_NICE))
            idle &+= ticks(info, base + Int(CPU_STATE_IDLE))
        }
        return CPUTicks(busy: busy, idle: idle)
    }

    private static func ticks(_ info: processor_info_array_t, _ index: Int) -> UInt32 {
        UInt32(bitPattern: info[index])
    }

    private static func release(_ info: processor_info_array_t, count: mach_msg_type_number_t) {
        let bytes = vm_size_t(count) * vm_size_t(MemoryLayout<integer_t>.size)
        vm_deallocate(mach_task_self_, vm_address_t(bitPattern: info), bytes)
    }
}
