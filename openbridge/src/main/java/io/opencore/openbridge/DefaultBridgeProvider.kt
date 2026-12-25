package io.opencore.openbridge

/** Package-private provider in the Android ART process used by ArtBridge. */
internal class DefaultBridgeProvider(
    private val host: AndroidModuleHost,
) : BridgeProvider {
    override fun supports(capability: String): Boolean = when (capability) {
        Capability.DISPLAY -> host.handler(capability) is DisplayHandler
        Capability.SENSORS -> host.handler(capability) is SensorHandler
        else -> host.handler(capability) != null
    }

    override fun displayInfo(): DisplayInfo {
        if (!supports(Capability.DISPLAY)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "display capability is not available")
        }
        return (host.handler(Capability.DISPLAY) as DisplayHandler).displayInfo()
    }

    override fun openSensors(listener: SensorListener, vararg types: SensorType): SensorHandle {
        if (!supports(Capability.SENSORS)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "sensor capability is not available")
        }
        return (host.handler(Capability.SENSORS) as SensorHandler).openSensors(listener, *types)
    }
}
