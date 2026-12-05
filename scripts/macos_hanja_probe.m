// Loaded into native_ime. AppKit delivers the keys to the real Korean IME.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

static void post_key(CGKeyCode code, CGEventFlags flags) {
    for (int down = 1; down >= 0; down--) {
        CGEventRef key = CGEventCreateKeyboardEvent(NULL, code, down);
        if (key) {
            CGEventSetFlags(key, flags);
            NSEvent *event = [NSEvent eventWithCGEvent:key];
            CFRelease(key);
            if (event) {
                [NSApp postEvent:event atStart:NO];
            }
        }
    }
}

static void after_ms(int64_t ms, dispatch_block_t run) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, ms * NSEC_PER_MSEC),
            dispatch_get_main_queue(), run);
}

static void convert(NSView *view) {
    NSString *mode = NSProcessInfo.processInfo.environment[@"ZGX_HANJA_PROBE"];
    BOOL select = [mode isEqualToString:@"selected"];
    BOOL commit_first = select || [mode isEqualToString:@"committed"];
    post_key(kVK_ANSI_G, 0);
    post_key(kVK_ANSI_K, 0);
    post_key(kVK_ANSI_S, 0);
    if (commit_first) {
        after_ms(240, ^{ post_key(kVK_Space, 0); });
        after_ms(320, ^{ post_key(kVK_Delete, 0); });
    }
    if (select) {
        // Select just the syllable, even in the text area with a newline.
        after_ms(420, ^{ post_key(kVK_LeftArrow, kCGEventFlagMaskShift); });
    }
    after_ms(580, ^{ post_key(kVK_Return, kCGEventFlagMaskAlternate); });
    after_ms(1040, ^{
        id<NSTextInputClient> client = (id)view;
        NSRange range = client.markedRange;
        if (range.location != NSNotFound) {
            NSAttributedString *text =
                [client attributedSubstringForProposedRange:range actualRange:NULL];
            printf("HANJA_CANDIDATE %lu %lu %s\n", (unsigned long)range.location,
                    (unsigned long)range.length, text.string.UTF8String ?: "");
            fflush(stdout);
        }
        BOOL cancel = [mode isEqualToString:@"cancel"];
        post_key(cancel ? kVK_Escape : kVK_Return, 0);
    });
}

static void warm_up_and_convert(NSWindow *window) {
    NSView *view = window.contentView;
    if (!window.isKeyWindow || window.firstResponder != view) {
        fprintf(stderr, "The example's content view did not get keyboard focus.\n");
        return;
    }
    if (![view.inputContext.selectedKeyboardInputSource
                isEqualToString:@"com.apple.inputmethod.Korean.2SetKorean"]) {
        fprintf(stderr, "Select Apple 2-Set Korean before running the probe.\n");
        return;
    }
    // Keep this probe independent of the Korean first-key startup behaviour.
    // Finish the warm-up character and erase it and the trailing space.
    post_key(kVK_ANSI_R, 0);
    post_key(kVK_Space, 0);
    post_key(kVK_Delete, 0);
    post_key(kVK_Delete, 0);
    after_ms(250, ^{ convert(view); });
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
            after_ms(150, ^{ warm_up_and_convert(window); });
        }];
    }
}
