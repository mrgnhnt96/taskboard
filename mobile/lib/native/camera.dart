import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Whether the app may look through the camera.
enum CameraAccess {
  allowed,
  refused,

  /// A simulator has none.
  missing,
}

/// The camera, which Swift shows and reads the codes from.
abstract final class Camera {
  /// Also the name of the view with its picture.
  static const view = 'com.mrgnhnt.taskboard/camera';
  static const _channel = MethodChannel(view);

  /// Asks the owner the first time.
  static Future<CameraAccess> ask() async {
    try {
      return CameraAccess.values.byName((await _channel.invokeMethod<String>('ask'))!);
    } on MissingPluginException {
      return CameraAccess.missing;
    }
  }

  /// Told of each code while the picture is on the screen, many times a second. Null to stop.
  static set onCode(ValueSetter<String>? found) => _channel.setMethodCallHandler(
    found == null
        ? null
        : (call) async {
            if (call.method == 'found') found(call.arguments as String);
          },
  );
}
