import EveryrustDevice
import EveryrustFiles
import EveryrustHost
import EveryrustPhotos
import EveryrustShare
import SwiftUI

@main
struct AppMain: App {
    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: [
                SharePlugin(), PhotosPlugin(), DevicePlugin(), FilesPlugin(),
            ])
        }
    }
}
