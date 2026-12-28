#import <Vision/Vision.h>

// Caller supplies a decoded, bounded preview. Return only UTF-8, never an image or path.
size_t nutbook_screenshot_text(const unsigned char *png, size_t length,
                               char *output, size_t capacity) {
    @autoreleasepool {
        VNRecognizeTextRequest *request = [[VNRecognizeTextRequest alloc] init];
        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.recognitionLanguages = @[@"zh-Hans", @"en-US"];
        NSData *data = [NSData dataWithBytes:png length:length];
        VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithData:data options:@{}];
        if (![handler performRequests:@[request] error:nil]) return 0;
        NSMutableArray<NSString *> *lines = [NSMutableArray array];
        for (VNRecognizedTextObservation *item in request.results) {
            VNRecognizedText *text = [item topCandidates:1].firstObject;
            if (text.confidence >= 0.4 && text.string.length) [lines addObject:text.string];
        }
        NSString *result = [lines componentsJoinedByString:@"\n"];
        NSUInteger used = 0;
        [result getBytes:output maxLength:capacity usedLength:&used encoding:NSUTF8StringEncoding
                 options:0 range:NSMakeRange(0, result.length) remainingRange:NULL];
        return used;
    }
}
