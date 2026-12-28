import EveryrustDevice
import EveryrustFiles
import EveryrustHost
import EveryrustMaps
import EveryrustNotifications
import EveryrustPhotos
import EveryrustScan
import EveryrustShare
import EveryrustSound
import EveryrustUI
import EveryrustUnlock
import SwiftUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [
        SharePlugin(), PhotosPlugin(), DevicePlugin(), FilesPlugin(), NotificationsPlugin(),
        UnlockPlugin(), MapsPlugin(), ScanPlugin(), SoundPlugin(),
    ]

    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: plugins)
        }
    }
}
