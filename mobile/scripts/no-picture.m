// Loaded into the release build by no-port.sh. A phone's graphics code crashes on the simulator's
// GPU, so this gives the app nothing to draw on. Everything but the picture runs as it is.
#import <QuartzCore/CAMetalLayer.h>
#import <objc/runtime.h>

static id noDrawable(id self, SEL name) { return nil; }

__attribute__((constructor)) static void start(void) {
  for (NSString *name in @[ @"CAMetalLayer", @"FlutterMetalLayer" ]) {
    Method method = class_getInstanceMethod(NSClassFromString(name), @selector(nextDrawable));
    if (method) method_setImplementation(method, (IMP)noDrawable);
  }
}
