// Loaded into native_ime. The keys and clicks go through the AppKit event queue.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

static void post_keys(const CGKeyCode *keys, size_t count) {
    for (size_t i = 0; i < count; i++) {
        for (int down = 1; down >= 0; down--) {
            CGEventRef key = CGEventCreateKeyboardEvent(NULL, keys[i], down);
            if (key) {
                NSEvent *event = [NSEvent eventWithCGEvent:key];
                CFRelease(key);
                if (event) {
                    [NSApp postEvent:event atStart:NO];
                }
            }
        }
    }
}

static void click(NSWindow *window, CGFloat y) {
    NSView *view = window.contentView;
    NSPoint point = NSMakePoint(100, view.isFlipped ? y : NSHeight(view.bounds) - y);
    point = [view convertPoint:point toView:nil];
    const NSEventType types[] = {NSEventTypeMouseMoved, NSEventTypeLeftMouseDown, NSEventTypeLeftMouseUp};
    for (size_t i = 0; i < sizeof(types) / sizeof(types[0]); i++) {
        NSEvent *event = [NSEvent mouseEventWithType:types[i] location:point
                modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime
                windowNumber:window.windowNumber context:nil eventNumber:0 clickCount:1 pressure:0];
        [NSApp postEvent:event atStart:NO];
    }
}

static void after_ms(int64_t ms, dispatch_block_t run) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, ms * NSEC_PER_MSEC),
            dispatch_get_main_queue(), run);
}

static void compose_and_move(NSWindow *window) {
    const char *mode = getenv("ZGX_IME_PROBE_BLUR");
    if (!mode) {
        return;
    }
    if (![window.contentView.inputContext.selectedKeyboardInputSource
                isEqualToString:@"com.apple.inputmethod.Korean.2SetKorean"]) {
        fprintf(stderr, "Select Apple 2-Set Korean before running the probe.\n");
        return;
    }
    click(window, 83);
    after_ms(250, ^{
        // Warm up the input context and remove the warmup text. This probe
        // also runs on a build with the unrelated cold-launch issue.
        const CGKeyCode warmup[] = {kVK_ANSI_R, kVK_Space, kVK_Delete, kVK_Delete};
        post_keys(warmup, sizeof(warmup) / sizeof(*warmup));
        after_ms(250, ^{
            // 한글입력, leaving 력 marked.
            const CGKeyCode keys[] = {
                kVK_ANSI_G, kVK_ANSI_K, kVK_ANSI_S, kVK_ANSI_R, kVK_ANSI_M, kVK_ANSI_F,
                kVK_ANSI_D, kVK_ANSI_L, kVK_ANSI_Q, kVK_ANSI_F, kVK_ANSI_U, kVK_ANSI_R,
            };
            post_keys(keys, sizeof(keys) / sizeof(*keys));
            after_ms(400, ^{
                id<NSTextInputClient> client = (id)window.contentView;
                printf("BEFORE_ACTION marked=%s\n", [client hasMarkedText] ? "true" : "false");
                fflush(stdout);
                if (strcmp(mode, "resign") == 0) {
                    [window resignKeyWindow];
                } else if (strcmp(mode, "tab") == 0) {
                    const CGKeyCode key = kVK_Tab;
                    post_keys(&key, 1);
                } else if (strcmp(mode, "line") == 0) {
                    click(window, 115);
                } else {
                    click(window, strcmp(mode, "field") == 0 ? 174 : 290);
                }
                after_ms(400, ^{
                    printf("AFTER_ACTION marked=%s key=%s\n",
                            [client hasMarkedText] ? "true" : "false",
                            window.isKeyWindow ? "true" : "false");
                    fflush(stdout);
                    if (strcmp(mode, "field") == 0 || strcmp(mode, "line") == 0) {
                        const CGKeyCode next[] = {kVK_ANSI_R, kVK_ANSI_K, kVK_Space};
                        post_keys(next, sizeof(next) / sizeof(*next));
                    }
                });
            });
        });
    });
}

__attribute__((constructor)) static void observe_startup(void) {
    @autoreleasepool {
        static id observer;
        observer = [NSNotificationCenter.defaultCenter
                addObserverForName:NSWindowDidBecomeKeyNotification object:nil queue:nil
                usingBlock:^(NSNotification *note) {
            [NSNotificationCenter.defaultCenter removeObserver:observer];
            observer = nil;
            NSWindow *window = note.object;
            dispatch_async(dispatch_get_main_queue(), ^{
                if (window.isKeyWindow && window.firstResponder == window.contentView) {
                    compose_and_move(window);
                }
            });
        }];
    }
}
