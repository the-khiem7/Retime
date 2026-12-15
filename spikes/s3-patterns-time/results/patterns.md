max accepted year: 2027; patterns: 17; cases: 121

| # | group | name | expected | got | winner | candidates | ok |
|---|---|---|---|---|---|---|---|
| 1 | table | `IMG20250105220012.jpg` | 2025-01-05 22:00:12 | 2025-01-05 22:00:12 | prefixed-compact | prefixed-compact:`IMG20250105220012`:ok; compact-14:`20250105220012`:ok | yes |
| 2 | table | `VID20231226211714.mp4` | 2023-12-26 21:17:14 | 2023-12-26 21:17:14 | prefixed-compact | prefixed-compact:`VID20231226211714`:ok; compact-14:`20231226211714`:ok | yes |
| 3 | table | `VID_20220130_220908.mp4` | 2022-01-30 22:09:08 | 2022-01-30 22:09:08 | prefixed-underscore | prefixed-underscore:`VID_20220130_220908`:ok; compact-underscore:`20220130_220908`:ok | yes |
| 4 | table | `PXL_20250105_220723456.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 5 | table | `20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 6 | table | `20250105_220723(1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 7 | table | `20250105220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 8 | table | `2025-01-05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 9 | table | `Screenshot 2025-06-29 020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`Screenshot 2025-06-29 020900`:ok | yes |
| 10 | table | `Screenshot 2025-06-29 020900 (1).png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`Screenshot 2025-06-29 020900`:ok | yes |
| 11 | table | `Screenshot_2025-06-29-02-09-00-123_com.app.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-dashed | screenshot-dashed:`Screenshot_2025-06-29-02-09-00-123`:ok | yes |
| 12 | table | `Screenshot_20250629-020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 13 | table | `WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 14 | table | `retouch_2025092312491695.jpg` | 2025-09-23 12:49:16 | 2025-09-23 12:49:16 | retouch | retouch:`retouch_2025092312491695`:ok | yes |
| 15 | table | `photo_2025-01-05_22-07-23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`photo_2025-01-05_22-07-23`:ok | yes |
| 16 | table | `DJI_20250105220723_0001_D.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001_D`:ok | yes |
| 17 | table | `mmexport1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`mmexport1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 18 | table | `Snapchat-1736114843.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-s-prefixed | epoch-s-prefixed:`Snapchat-1736114843`:ok | yes |
| 19 | table | `IMG_1736114843000_999.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-bare | epoch-ms-bare:`1736114843000`:ok | yes |
| 20 | table | `IMG-20250105-WA0001.jpg` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`IMG-20250105-WA0001`:ok | yes |
| 21 | table | `WhatsApp Image 2025-09-08.jpeg` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 22 | DET-15 | `PXL_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 23 | DET-15 | `IMG20250923080339.heic` | 2025-09-23 08:03:39 | 2025-09-23 08:03:39 | prefixed-compact | prefixed-compact:`IMG20250923080339`:ok; compact-14:`20250923080339`:ok | yes |
| 24 | DET-15 | `VID20250105215316.mp4` | 2025-01-05 21:53:16 | 2025-01-05 21:53:16 | prefixed-compact | prefixed-compact:`VID20250105215316`:ok; compact-14:`20250105215316`:ok | yes |
| 25 | DET-15 | `VID20250922170304.mp4` | 2025-09-22 17:03:04 | 2025-09-22 17:03:04 | prefixed-compact | prefixed-compact:`VID20250922170304`:ok; compact-14:`20250922170304`:ok | yes |
| 26 | DET-15 | `2025-02-30_10.00.00.jpg` | InvalidDate | InvalidDate | - | dashed-dot:`2025-02-30_10.00.00`:InvalidDate | yes |
| 27 | DET-15 | `20251301_000000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20251301_000000`:InvalidDate | yes |
| 28 | DET-15 | `20250229_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250229_120000`:InvalidDate | yes |
| 29 | DET-15 | `20240229_120000.jpg` | 2024-02-29 12:00:00 | 2024-02-29 12:00:00 | compact-underscore | compact-underscore:`20240229_120000`:ok | yes |
| 30 | DET-15 | `20250105_226000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_226000`:InvalidDate | yes |
| 31 | DET-15 | `00000105_220723.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`00000105_220723`:InvalidDate | yes |
| 32 | DET-15 | `2025010522.jpg` | NoPattern | NoPattern | - | - | yes |
| 33 | DET-15 | `holiday.jpg` | NoPattern | NoPattern | - | - | yes |
| 34 | DET-15 | `12345678901234567.jpg` | NoPattern | NoPattern | - | - | yes |
| 35 | DET-16 | `Screenshot_20250629-020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 36 | DET-16 | `IMG20250105220012.jpg` | 2025-01-05 22:00:12 | 2025-01-05 22:00:12 | prefixed-compact | prefixed-compact:`IMG20250105220012`:ok; compact-14:`20250105220012`:ok | yes |
| 37 | DET-16 | `WhatsApp Image 2025-09-08 at 16.29.32.jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 38 | camera | `IMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 39 | camera | `img_20250105_220723.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`img_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 40 | camera | `IMG_20250105_220723 (1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 41 | camera | `IMG_20250105_220723-edited.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 42 | camera | `IMG_20250105_220723~2.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 43 | camera | `IMG_20250105_220723_123.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 44 | camera | `MVIMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 45 | camera | `PXL_20250105_220723456.NIGHT.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 46 | camera | `PXL_20250105_220723456~2.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 47 | camera | `VID_20250105_220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`VID_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 48 | camera | `20250105_220723_HDR.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 49 | camera | `20250105_220723-edited.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 50 | camera | `20250105_220723~2.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 51 | camera | `20250105-220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105-220723`:ok | yes |
| 52 | camera | `20250105_220723.jpg.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 53 | camera | `IMG_20250105220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 54 | camera | `VID-20250105220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 55 | camera | `2025-01-05 22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05 22.07.23`:ok | yes |
| 56 | camera | `2025_01_05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025_01_05_22.07.23`:ok | yes |
| 57 | camera | `2025-01-05_22.07.23 (1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 58 | camera | `DJI_20250105220723_0001_D.MP4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001_D`:ok | yes |
| 59 | camera | `DJI_20250105220723_0001.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001`:ok | yes |
| 60 | camera | `Zalo_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 61 | camera | `20250105_220723_to_20250106_080000.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok; compact-underscore:`20250106_080000`:ok | yes |
| 62 | camera | `a.b.20250105_220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 63 | camera | `20250105_220723` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 64 | camera | `20000229_120000.jpg` | 2000-02-29 12:00:00 | 2000-02-29 12:00:00 | compact-underscore | compact-underscore:`20000229_120000`:ok | yes |
| 65 | camera | `19700101_000000.jpg` | 1970-01-01 00:00:00 | 1970-01-01 00:00:00 | compact-underscore | compact-underscore:`19700101_000000`:ok | yes |
| 66 | messenger | `WhatsApp Video 2025-09-08 at 16.29.32.mp4` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Video 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Video 2025-09-08`:ok | yes |
| 67 | messenger | `whatsapp image 2025-09-08 at 16.29.32 (1).jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`whatsapp image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`whatsapp image 2025-09-08`:ok | yes |
| 68 | messenger | `WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 69 | messenger | `WhatsApp Video 2025-09-08.mp4` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Video 2025-09-08`:ok | yes |
| 70 | messenger | `IMG-20250105-WA0001 (1).jpg` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`IMG-20250105-WA0001`:ok | yes |
| 71 | messenger | `VID-20250105-WA0003.mp4` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`VID-20250105-WA0003`:ok | yes |
| 72 | messenger | `photo_2025-01-05_22-07-23 (2).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`photo_2025-01-05_22-07-23`:ok | yes |
| 73 | messenger | `video_2025-01-05_22-07-23.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`video_2025-01-05_22-07-23`:ok | yes |
| 74 | messenger | `mmexport1736114843000.mp4` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`mmexport1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 75 | messenger | `FB_IMG_1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`FB_IMG_1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 76 | messenger | `wx_camera_1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`wx_camera_1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 77 | messenger | `Snapchat-1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`Snapchat-1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 78 | messenger | `FB_IMG_1736114843.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-s-prefixed | epoch-s-prefixed:`FB_IMG_1736114843`:ok | yes |
| 79 | messenger | `1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-bare | epoch-ms-bare:`1736114843000`:ok | yes |
| 80 | messenger | `Screenshot_2025-06-29-02-09-00.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-dashed | screenshot-dashed:`Screenshot_2025-06-29-02-09-00`:ok | yes |
| 81 | messenger | `screenshot 2025-06-29 020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`screenshot 2025-06-29 020900`:ok | yes |
| 82 | messenger | `Screenshot_20250629-020900_Chrome.jpg` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 83 | unicode | `Ảnh 20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 84 | unicode | `Hà Nội 2025-01-05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 85 | unicode | `Kỷ niệm Đà Lạt IMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 86 | unicode | `Chụp màn hình_20250105_220723.png` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 87 | unicode | `Ảnh chụp màn hình 2025-06-29 020900.png` | NoPattern | NoPattern | - | - | yes |
| 88 | unicode | `IMG_２０２５０１０５_２２０７２３.jpg` | NoPattern | NoPattern | - | - | yes |
| 89 | unicode | `IMG_٢٠٢٥٠١٠٥_٢٢٠٧٢٣.jpg` | NoPattern | NoPattern | - | - | yes |
| 90 | trap | `IMG_20991231_235959.jpg` | OutOfRange | OutOfRange | - | prefixed-underscore:`IMG_20991231_235959`:OutOfRange; compact-underscore:`20991231_235959`:OutOfRange | yes |
| 91 | trap | `IMG_19691231_235959.jpg` | OutOfRange | OutOfRange | - | prefixed-underscore:`IMG_19691231_235959`:OutOfRange; compact-underscore:`19691231_235959`:OutOfRange | yes |
| 92 | trap | `20250230_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250230_120000`:InvalidDate | yes |
| 93 | trap | `20250431_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250431_120000`:InvalidDate | yes |
| 94 | trap | `20250105_240000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_240000`:InvalidDate | yes |
| 95 | trap | `20250105_220760.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_220760`:InvalidDate | yes |
| 96 | trap | `21000229_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`21000229_120000`:InvalidDate | yes |
| 97 | trap | `mmexport0999999999999.jpg` | OutOfRange | OutOfRange | - | epoch-ms-prefixed:`mmexport0999999999999`:OutOfRange; epoch-ms-bare:`0999999999999`:OutOfRange | yes |
| 98 | trap | `mmexport9999999999999.jpg` | OutOfRange | OutOfRange | - | epoch-ms-prefixed:`mmexport9999999999999`:OutOfRange; epoch-ms-bare:`9999999999999`:OutOfRange | yes |
| 99 | trap | `0912345678.jpg` | NoPattern | NoPattern | - | - | yes |
| 100 | trap | `1736114843.jpg` | NoPattern | NoPattern | - | - | yes |
| 101 | trap | `84912345678901.jpg` | InvalidDate | InvalidDate | - | compact-14:`84912345678901`:InvalidDate | yes |
| 102 | trap | `99991231235959.jpg` | OutOfRange | OutOfRange | - | compact-14:`99991231235959`:OutOfRange | yes |
| 103 | trap | `1234567890123.jpg` | epoch 1234567890 = 2009-02-13 23:31:30Z | epoch 1234567890 = 2009-02-13 23:31:30Z | epoch-ms-bare | epoch-ms-bare:`1234567890123`:ok | yes |
| 104 | trap | `8934567890123.jpg` | OutOfRange | OutOfRange | - | epoch-ms-bare:`8934567890123`:OutOfRange | yes |
| 105 | trap | `ſcreenshot 2025-06-29 020900.png` | NoPattern | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`ſcreenshot 2025-06-29 020900`:ok | **NO** |
| 106 | trap | `12345678901234.jpg` | InvalidDate | InvalidDate | - | compact-14:`12345678901234`:InvalidDate | yes |
| 107 | trap | `123456789012345.jpg` | NoPattern | NoPattern | - | - | yes |
| 108 | trap | `received_1234567890123456.jpeg` | NoPattern | NoPattern | - | - | yes |
| 109 | trap | `IMG_2025010522072300.jpg` | NoPattern | NoPattern | - | - | yes |
| 110 | trap | `IMG20250105220012123.jpg` | NoPattern | NoPattern | - | - | yes |
| 111 | trap | `IMG_20250105_2207231234.jpg` | NoPattern | NoPattern | - | - | yes |
| 112 | trap | `20250105_220723123.jpg` | NoPattern | NoPattern | - | - | yes |
| 113 | trap | `BURST20250105220723123_COVER.jpg` | NoPattern | NoPattern | - | - | yes |
| 114 | trap | `GOPR0001.JPG` | NoPattern | NoPattern | - | - | yes |
| 115 | trap | `GX010001.MP4` | NoPattern | NoPattern | - | - | yes |
| 116 | trap | `holiday 2025.jpg` | NoPattern | NoPattern | - | - | yes |
| 117 | gap | `WIN_20250105_22_07_23_Pro.jpg` | NoPattern | NoPattern | - | - | yes |
| 118 | gap | `Screenshot 2025-06-29 at 14.30.05.png` | NoPattern | NoPattern | - | - | yes |
| 119 | gap | `signal-2025-01-05-22-07-23-123.jpg` | NoPattern | NoPattern | - | - | yes |
| 120 | gap | `2025-01-05 22-07-23.mkv` | NoPattern | NoPattern | - | - | yes |
| 121 | gap | `05-01-2025_22.07.23.jpg` | NoPattern | NoPattern | - | - | yes |

mismatches: 1 of 121
proposed table differs: `ſcreenshot 2025-06-29 020900.png`: 2025-06-29 02:09:00 [screenshot-space] -> NoPattern [-]
proposed table: 1 cases differ from the table as written; 0 mismatches against expectations
boundary violations: 0
throughput: 242000 detections in 2311.2 ms = 9.55 us per name (sink 270000)
distinct bodies: 17 of 17
random 14-digit strings: 20000000 trials; valid calendar and clock (any year 1..9999): 50792 (0.2540%)
random 14-digit strings accepted with year range 1970..=cur+1: 351 (0.00176%)
random 14-digit strings accepted with year range 1990..=cur+1: 224 (0.00112%)
random 14-digit strings accepted with year range 2000..=cur+1: 154 (0.00077%)
