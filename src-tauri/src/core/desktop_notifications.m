#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>

extern void nutbook_notification_open(const char *identifier);

API_AVAILABLE(macos(10.14))
@interface NutbookNotificationDelegate : NSObject <UNUserNotificationCenterDelegate>
@end

@implementation NutbookNotificationDelegate
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
 didReceiveNotificationResponse:(UNNotificationResponse *)response
          withCompletionHandler:(void (^)(void))completionHandler {
    if ([response.actionIdentifier isEqualToString:UNNotificationDefaultActionIdentifier]) {
        nutbook_notification_open(response.notification.request.identifier.UTF8String);
    }
    completionHandler();
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completionHandler {
    if (![notification.request.content.userInfo[@"presentInForeground"] boolValue]) {
        completionHandler(UNNotificationPresentationOptionNone);
        return;
    }
    if (@available(macOS 11.0, *)) {
        completionHandler(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
    } else {
        completionHandler(UNNotificationPresentationOptionAlert);
    }
}
@end

API_AVAILABLE(macos(10.14))
static UNUserNotificationCenter *notificationCenter(void) {
    // UserNotifications needs a real app bundle and can raise in a bare executable.
    if (![[[NSBundle mainBundle] bundleURL].pathExtension isEqualToString:@"app"]) {
        return nil;
    }
    return UNUserNotificationCenter.currentNotificationCenter;
}

bool nutbook_notifications_install(void) {
    if (@available(macOS 10.14, *)) {
        static NutbookNotificationDelegate *delegate;
        UNUserNotificationCenter *center = notificationCenter();
        if (!center) return false;
        delegate = [NutbookNotificationDelegate new];
        center.delegate = delegate;
        return true;
    }
    return false;
}

typedef enum {
    NutbookNotificationUnavailable = 0,
    NutbookNotificationBannerEnabled = 1,
    NutbookNotificationSettingsRequired = 2
} NutbookNotificationPermission;

typedef void (*NutbookNotificationPermissionCallback)(int, void *);

API_AVAILABLE(macos(10.14))
static NutbookNotificationPermission bannerPermission(UNNotificationSettings *settings) {
    bool enabled = settings.authorizationStatus == UNAuthorizationStatusAuthorized &&
                   settings.alertSetting == UNNotificationSettingEnabled &&
                   settings.alertStyle != UNAlertStyleNone;
    return enabled ? NutbookNotificationBannerEnabled : NutbookNotificationSettingsRequired;
}

void nutbook_notifications_request_permission(NutbookNotificationPermissionCallback callback,
                                              void *context) {
    if (@available(macOS 10.14, *)) {
        UNUserNotificationCenter *center = notificationCenter();
        if (center) {
            [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
                if (settings.authorizationStatus != UNAuthorizationStatusNotDetermined) {
                    callback(bannerPermission(settings), context);
                    return;
                }
                [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                                    completionHandler:^(BOOL granted, NSError *error) {
                    if (error) {
                        NSLog(@"NUTBOOK notification authorization: %@", error);
                        callback(NutbookNotificationUnavailable, context);
                        return;
                    }
                    if (!granted) {
                        callback(NutbookNotificationSettingsRequired, context);
                        return;
                    }
                    [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *updated) {
                        callback(bannerPermission(updated), context);
                    }];
                }];
            }];
            return;
        }
    }
    callback(NutbookNotificationUnavailable, context);
}

void nutbook_notifications_deliver(const char *id, const char *title, const char *body,
                                   bool allowInForeground) {
    if (@available(macOS 10.14, *)) {
        NSString *identifier = [NSString stringWithUTF8String:id];
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = [NSString stringWithUTF8String:title];
        content.body = [NSString stringWithUTF8String:body];
        if (allowInForeground) content.userInfo = @{ @"presentInForeground": @YES };
        UNUserNotificationCenter *center = notificationCenter();
        [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
            if (settings.authorizationStatus != UNAuthorizationStatusAuthorized &&
                settings.authorizationStatus != UNAuthorizationStatusProvisional) return;
            UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:identifier
                                                                                  content:content
                                                                                  trigger:nil];
            [center addNotificationRequest:request withCompletionHandler:^(NSError *error) {
                if (error) NSLog(@"NUTBOOK notification delivery: %@", error);
            }];
        }];
    }
}
