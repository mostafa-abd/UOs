/**
 * Places for the forecast: every line is a country and its cities with latitude and longitude,
 * the largest first. The list is in the system, so choosing a place asks nobody.
 * From Wikidata, which gave its data to the public domain (CC0).
 */
const lines = `CN;Chongqing,29.55,106.51;Shanghai,31.23,121.47;Beijing,39.9,116.41;Chengdu,30.66,104.06;Guangzhou,23.13,113.26;Shenzhen,22.55,114.05;Tianjin,39.15,117.21;Xi'an,34.26,108.94;Suzhou,31.3,120.62;Zhengzhou,34.75,113.66;Wuhan,30.59,114.3;Hangzhou,30.25,120.17;Baoding,38.87,115.48;Linyi,35.1,118.35;Shijiazhuang,38.04,114.51;Dongguan,23.05,113.75;Qingdao,36.12,120.4;Changsha,28.2,112.97;Harbin,45.75,126.63;Nanyang,33,112.53;Wenzhou,28,120.66;Foshan,23.03,113.11;Handan,36.61,114.49;Ningbo,29.88,121.55;Weifang,36.72,119.1;Hefei,31.86,117.28;Nanjing,32.06,118.78;Jinan,36.67,116.98;Xuzhou,34.26,117.19;Shenyang,41.8,123.43;Changchun,43.88,125.32;Zhoukou,33.63,114.64;Ganzhou,25.83,114.93;Heze,35.23,115.43;Quanzhou,24.91,118.59;Nanning,22.82,108.32;Kunming,25.04,102.71;Jining,35.4,116.57;Fuzhou,26.08,119.29;Fuyang,32.9,115.8;Shangqiu,34.43,115.65;Nantong,31.98,120.89;Tangshan,39.63,118.17;Wuxi,31.57,120.28;Dalian,38.9,121.6;Hong Kong,22.28,114.16;Cangzhou,38.3,116.85;Xingtai,37.07,114.48;Yantai,37.46,121.45;Luoyang,34.66,112.42;Jinhua,29.1,119.65;Zhumadian,32.98,114.03;Zhanjiang,21.2,110.4;Bijie,27.3,105.29;Yancheng,33.35,120.16;Hengyang,26.9,112.59;Taizhou,28.66,121.42;Zunyi,27.7,106.93;Shaoyang,27.24,111.47;Shangrao,28.44,117.96;Huanggang,30.45,114.88;Nanchang,28.68,115.89;Xinxiang,35.3,113.89;Xinyang,32.13,114.07;Maoming,21.66,110.92;Huizhou,23.11,114.42;Guiyang,26.58,106.71;Liaocheng,36.45,115.98;Yulin,22.63,110.15;Changde,29.04,111.68;Yueyang,29.36,113.12;Qujing,25.51,103.8;Pudong New Area,31.22,121.54;Xiangyang,32.07,112.15;Dezhou,37.45,116.31;Nanchong,30.8,106.08;Jieyang,23.55,116.36;Jingzhou,30.32,112.24;Shantou,23.35,116.68;Anyang,36.1,114.35;Tai'an,36.2,117.08;Dazhou,31.22,107.49;Langfang,39.52,116.7;Suihua,46.64,126.98;Jiaxing,30.75,120.75;Qiqihar,47.34,123.95;Taiyuan,37.87,112.54;Yongzhou,26.45,111.6;Changzhou,31.81,119.97;Shaoxing,30,120.58;Xiamen,24.48,118.08;Yuncheng,35.03,111;Zhaotong,27.33,103.71;Guilin,25.27,110.28;Zhangzhou,24.51,117.66;Yichun,27.8,114.38;Bozhou,33.86,115.77;Pingdingshan,33.73,113.3;Suqian,33.93,118.28;Huaihua,27.55,109.96;Xiaogan,30.93,113.91;Yibin,28.76,104.64;Mianyang,31.47,104.74;Kaifeng,34.8,114.34;Jiangmen,22.58,113.08;Chenzhou,25.8,113.03;Zibo,36.78,118.05;Weinan,34.5,109.47;Jiujiang,29.7,116;Lianyungang,34.59,119.18;Yangzhou,32.39,119.44;Hengshui,37.73,115.69;Ji'an,27.12,114.98;Zhongshan,22.53,113.35;Yiyang,28.58,112.33;Jilin City,43.85,126.56;Guigang,23.11,109.59;Lu'an,31.75,116.51;Xuchang,34.02,113.82;Lanzhou,36.06,103.83;Zhangjiakou,40.81,114.88;Chifeng,42.26,118.88;Luzhou,28.89,105.44;Anqing,30.5,117.03;Liuzhou,24.33,109.43;Guang'an,30.47,106.63;Zhaoqing,23.05,112.47;Ürümqi,43.82,87.61;Zhuzhou,27.84,113.15;Yichang,30.71,111.28;Chuzhou,32.31,118.31;Linfen,36.08,111.51;Qingyuan,23.68,113.05;Xianyang,34.33,108.71;Loudi,27.73,111.99;Binzhou,37.38,118.01;Deyang,31.13,104.39;Meizhou,24.3,116.12;Zaozhuang,34.87,117.55;Puyang,35.76,115.03;Lüliang,37.52,111.14;Neijiang,29.59,105.06;Baise,23.9,106.62;Wuhu,31.33,118.36;Jiaozuo,35.23,113.23;Hechi,24.69,108.08
IN;Delhi,28.67,77.22;Mumbai,19.08,72.88;Bengaluru,12.98,77.59;Hyderabad,17.36,78.47;Ahmedabad,23.02,72.58;Chennai,13.08,80.28;Pune,18.52,73.86;Prayagraj,25.45,81.85;Surat,21.2,72.84;Kanpur,26.47,80.33;Kolkata,22.57,88.37;Lucknow,26.85,80.95;Vadodara,22.3,73.2;Jaipur,26.91,75.82;Nagpur,21.15,79.08;Ghaziabad,28.67,77.42;Rajkot,22.29,70.79;Visakhapatnam,17.69,83.29;Indore,22.72,75.86;Thane,19.18,72.96;Bhopal,23.26,77.41;Patna,25.61,85.14;Ludhiana,30.91,75.85;Agra,27.18,78.02;Meerut,28.98,77.71;Madurai,9.92,78.12;Jamshedpur,22.8,86.18;Nashik,20,73.78;Faridabad,28.41,77.31;Jabalpur,23.17,79.93;Vasai-Virar,19.47,72.8;Varanasi,25.32,83.01;Srinagar,34.09,74.81;Aurangabad,19.88,75.32;Amritsar,31.63,74.88;Navi Mumbai,19.03,73.01;Guwahati,26.18,91.75;Ranchi,23.36,85.33;Gwalior,26.21,78.18;Chandigarh,30.73,76.78;Vijayawada,16.52,80.62;Jodhpur,26.29,73.03;Raipur,21.24,81.63;Kota,25.18,75.83;Bareilly,28.36,79.42;Coimbatore,11,76.96;Solapur,17.67,75.9;Mysore,12.31,76.65;Tiruchirappalli,10.83,78.69;Moradabad,28.84,78.73;Jamnagar,22.47,70.07;Gurgaon,28.47,77.03;Aligarh,27.88,78.08;Jalandhar,31.33,75.58;Bhubaneswar,20.3,85.83;Mira-Bhayandar,19.3,72.85;Thiruvananthapuram,8.49,76.95;Dispur,26.15,91.77;Bhiwandi,19.3,73.07;Saharanpur,29.96,77.55;Warangal,17.98,79.6
MX;Greater Mexico City,19.43,-99.13;Mexico City,19.35,-99.14;Veracruz,19.19,-96.15;San Luis Potosí,22.15,-100.97;Tijuana,32.54,-117.04;León,21.12,-101.68;Ciudad Juárez,31.67,-106.42;Guadalajara,20.68,-103.34;Zapopan,20.72,-103.39;Monterrey,25.68,-100.32;Mexicali,32.64,-115.48;Aguascalientes,21.88,-102.3;Chihuahua City,28.64,-106.08;Mérida,20.97,-89.62;Cancún,21.16,-86.82;Saltillo,25.42,-100.99;Hermosillo,29.07,-110.96;Culiacán,24.79,-107.39;Querétaro,20.59,-100.39;Guadalupe,25.67,-100.21;Reynosa,26.09,-98.28;Torreón,25.54,-103.42;Acapulco,16.86,-99.89;Durango,24.02,-104.65;Tlaquepaque,20.64,-103.31;Irapuato,20.67,-101.35;Tuxtla Gutiérrez,16.75,-93.12;Ensenada,31.86,-116.61;Matamoros,25.85,-97.5;Mazatlán,23.22,-106.41;Xalapa,19.53,-96.92;Tonalá,20.62,-103.25;Tepic,21.5,-104.9;Nuevo Laredo,27.48,-99.53
BD;Dhaka,23.73,90.39;Gazipur,23.99,90.38;Narayanganj,23.62,90.5;Khulna,22.82,89.55;Sylhet,24.9,91.87;Tongi,23.88,90.4;Sirajganj,24.45,89.72;Rajshahi,24.37,88.6;Bogura,24.85,89.37;Savar,23.85,90.26
TR;Istanbul,41.01,28.96;Ankara,39.94,32.84;İzmir,38.41,27.14;Bursa,40.19,29.08;Antalya,36.91,30.7;Konya,37.85,32.52;Şanlıurfa,37.16,38.79;Adana,36.99,35.33;Diyarbakır,37.92,40.22;Gaziantep,37.06,37.38;Kayseri,38.72,35.49;Samsun,41.29,36.33;Balıkesir,39.65,27.88;Van,38.5,43.42;Mersin,36.8,34.62;Denizli,37.78,29.1;Eskişehir,39.78,30.52;Trabzon,41.01,39.72;Erzurum,39.91,41.28;Kadıköy,40.99,29.04;Batman,37.88,41.13;Kahramanmaraş,37.59,36.95;Malatya,38.35,38.31;Elazığ,38.67,39.22;Manisa,38.61,27.43;Antakya,36.2,36.16;İzmit,40.77,29.95;Sivas,39.75,37.02;Sarıyer,41.17,29.05;Bodrum,37.03,27.43
NG;Lagos,6.46,3.39;Kano,12,8.52;Port Harcourt,4.77,7.02;Ibadan,7.38,3.91;Benin City,6.32,5.61;Abuja,9.06,7.49;Onitsha,6.13,6.79;Maiduguri,11.83,13.15;Aba,5.12,7.37;Ogbomosho,8.13,4.25;Enugu,6.44,7.49;Owerri,5.48,7.03;Abeokuta,7.15,3.35;Ikeja,6.58,3.33;Akure,7.25,5.2;Ilorin,8.5,4.55;Jos,9.93,8.88;Zaria,11.07,7.7;Kaduna,10.51,7.42;Calabar,4.95,8.32;Osogbo,7.77,4.57;Bauchi,10.32,9.84;Lokoja,7.8,6.74;Jalingo,8.9,11.37;Makurdi,7.73,8.54;Ile Ife,7.47,4.57;Ado Ekiti,7.62,5.22;Dutse,11.7,9.33;Awka,6.22,7.08;Uyo,5.05,7.93;Sokoto,13.06,5.23;Lekki,6.49,3.72;Yola,9.2,12.48;Oyo,7.83,3.93;Gusau,12.16,6.67;Iseyin,7.97,3.6;Umuahia,5.53,7.48;Ondo,7.08,4.83;Yenegoa,4.92,6.26
PK;Karachi,24.86,67.01;Lahore,31.55,74.34;Faisalabad,31.42,73.08;Rawalpindi,33.6,73.07;Gujranwala,32.15,74.18;Peshawar,34.01,71.57;Multan,30.2,71.47;Hyderabad,25.38,68.37;Islamabad,33.7,73.04;Quetta,30.2,67.02;Bahawalpur,29.4,71.67;Parachinar,33.9,70.1;Sargodha,32.08,72.67;Shah Faisal Town,24.88,67.16;Sialkot,32.5,74.53;Sahiwal,30.67,73.11;Sukkur,27.7,68.87;Larkana,27.56,68.23;Chiniot,31.72,72.98;Sheikhupura,31.71,74;Rahim Yar Khan,28.42,70.3;Kabal,34.78,72.28;Jhang,31.27,72.32;Wah Cantonment,33.79,72.73;Dera Ghazi Khan,30.05,70.63;Gujrat,32.57,74.08;Bhawana,31.57,72.65;Malakwal,32.55,73.21;Mardan,34.2,72.04
CD;Kinshasa,-4.32,15.31;Mbuji-Mayi,-6.13,23.6;Kananga,-5.9,22.42;Lubumbashi,-11.66,27.48;Kisangani,0.52,25.19;Tshikapa,-6.42,20.8;Goma,-1.66,29.22;Bukavu,-2.49,28.84;Kabinda,-6.14,24.48;Mbandaka,0.05,18.26;Kolwezi,-10.72,25.47;Likasi,-10.98,26.73;Kikwit,-5.03,18.82
JP;Tokyo,35.69,139.69;Yokohama,35.45,139.63;Osaka,34.69,135.5;Nagoya,35.18,136.91;Sapporo,43.06,141.35;Fukuoka,33.59,130.4;Kawasaki,35.53,139.7;Kobe,34.69,135.2;Kyoto,35.01,135.77;Saitama,35.86,139.65;Hiroshima,34.39,132.46;Sendai,38.27,140.87;Chiba,35.61,140.11;Kitakyūshū,33.85,130.85;Sakai,34.57,135.48;Niigata,37.92,139.04;Hamamatsu,34.71,137.73;Kumamoto,32.8,130.71;Sagamihara,35.57,139.37;Okayama,34.66,133.92;Shizuoka,34.98,138.38;Funabashi,35.69,139.98;Kagoshima,31.6,130.56;Hachiōji-shi,35.67,139.32;Himeji,34.82,134.69;Utsunomiya,36.56,139.88;Matsuyama,33.84,132.77;Matsudo,35.79,139.9;Ichikawa,35.72,139.93;Higashiōsaka-shi,34.68,135.6;Nishinomiya,34.74,135.34;Ōita-shi,33.24,131.61;Kurashiki,34.59,133.77;Kanazawa,36.56,136.66;Fukuyama,34.49,133.36;Amagasaki,34.73,135.41;Fujisawa,35.34,139.49;Machida,35.55,139.44;Kashiwa,35.87,139.98;Aomori,40.82,140.75;Toyota,35.08,137.16;Takamatsu,34.34,134.05;Toyama,36.55,137.3;Gifu,35.43,136.76;Toyonaka,34.78,135.47;Miyazaki,31.91,131.42;Hirakata,34.81,135.65;Yokosuka,35.28,139.67;Okazaki,34.95,137.17;Suita,34.76,135.52;Ichinomiya,35.3,136.8;Takasaki,36.32,139;Toyohashi,34.77,137.39;Nagano,36.65,138.19;Kawagoe,35.93,139.49;Wakayama,34.23,135.17;Nara,34.69,135.8
VN;Ho Chi Minh City,10.78,106.7;Hanoi,21.02,105.84;Đồng Nai,11.11,107.18;Bắc Ninh,21.1,106.1;Cần Thơ,10.15,105.5;Da Nang,16.07,108.21;Haiphong,20.8,106.67;Quảng Ninh,21.25,107.33;Huế,16.46,107.59;Biên Hòa,10.95,106.82;Thủ Đức,10.79,106.75;Nha Trang,12.24,109.19;Vũng Tàu,10.4,107.14;Nam Định,20.42,106.17
PH;Metro Manila,14.58,121;Quezon City,14.65,121.05;Manila,14.6,120.98;Davao City,7.07,125.61;Caloocan,14.65,120.97;Taguig,14.52,121.05;Zamboanga,6.9,122.08;Cebu City,10.29,123.9;Pasig,14.56,121.08;Dasmariñas,14.33,120.94;Cagayan de Oro,8.48,124.65;General Santos,6.12,125.17;Bacoor,14.46,120.96;Las Piñas,14.45,120.98;Biñan,14.33,121.08;Muntinlupa,14.38,121.05;Lapu-Lapu,10.31,123.95;General Trias,14.38,120.88;Iloilo City,10.7,122.57;Marikina,14.65,121.1;Mactan,10.3,123.97;Mandaluyong,14.58,121.03;Pasay,14.54,121;Santa Rosa,14.32,121.12;Tarlac City,15.49,120.59;Malabon,14.66,120.96;Lipa,13.94,121.16;Butuan,8.95,125.54;Cotabato City,7.22,124.25;San Fernando,15.03,120.68;Iligan,8.23,124.25;Cabuyao,14.28,121.13;Mandaue,10.33,123.93;Batangas City,13.75,121.05
AR;Greater Buenos Aires,-34.61,-58.37;Buenos Aires,-34.6,-58.38;Córdoba,-31.42,-64.18;Rosario,-32.96,-60.64;San Miguel de Tucumán,-26.82,-65.22;Salta,-24.79,-65.41;Mar del Plata,-38,-57.55;San Juan,-31.54,-68.54;Lanús,-34.7,-58.4;Corrientes,-27.48,-58.82;Santa Fe,-31.63,-60.7;Avellaneda,-34.66,-58.37
RU;Moscow,55.75,37.62;Saint Petersburg,59.95,30.32;Novosibirsk,55.03,82.92;Yekaterinburg,56.84,60.61;Kazan,55.79,49.11;Nizhny Novgorod,56.33,44.01;Krasnodar,45.03,38.98;Samara,53.18,50.12;Rostov-on-Don,47.22,39.71;Omsk,54.97,73.38;Krasnoyarsk,56.01,92.87;Voronezh,51.67,39.21;Perm,58.01,56.25;Volgograd,48.71,44.51;Saratov,51.53,46.03;Tolyatti,53.52,49.42;Makhachkala,42.98,47.51;Barnaul,53.36,83.79;Izhevsk,56.85,53.22;Khabarovsk,48.48,135.07;Ulyanovsk,54.32,48.37;Irkutsk,52.29,104.28;Vladivostok,43.12,131.89;Yaroslavl,57.63,39.89;Naberezhnye Chelny,55.71,52.37;Tomsk,56.49,84.95;Kemerovo,55.33,86.07;Orenburg,51.77,55.1;Ryazan,54.63,39.74;Cheboksary,56.13,47.25;Kaliningrad,54.72,20.5;Penza,53.2,45;Kirov,58.6,49.65;Sochi,43.59,39.72;Astrakhan,46.35,48.03;Tula,54.2,37.62;Stavropol,45.05,41.98;Ulan-Ude,51.83,107.61;Kursk,51.74,36.19;Surgut,61.25,73.43;Tver,56.86,35.92;Magnitogorsk,53.38,59.03;Bryansk,53.24,34.37;Murmansk,68.97,33.08
BR;Greater Rio de Janeiro,-22.9,-43.21;São Paulo,-23.55,-46.63;Rio de Janeiro,-22.91,-43.21;Brasília,-15.79,-47.88;Salvador,-12.98,-38.49;Belo Horizonte,-19.93,-43.94;Manaus,-3.12,-60.02;Curitiba,-25.43,-49.27;Recife,-8.05,-34.88;Goiânia,-16.68,-49.26;Porto Alegre,-30.03,-51.23;Guarulhos,-23.47,-46.53;Belém,-1.46,-48.5;Nova Iguaçu,-22.76,-43.45;Campinas,-22.9,-47.06;São Luís,-2.53,-44.3;Campo Grande,-20.44,-54.65;São Gonçalo,-22.83,-43.05;Duque de Caxias,-22.79,-43.31;Teresina,-5.09,-42.82;João Pessoa,-7.12,-34.88;São Bernardo do Campo,-23.69,-46.56;Uberlândia,-18.92,-48.28;Natal,-5.79,-35.21;Santo André,-23.65,-46.53;São José dos Campos,-23.18,-45.89;Ribeirão Preto,-21.18,-47.81;Sorocaba,-23.5,-47.46;Jaboatão dos Guararapes,-8.11,-35.02;Cuiabá,-15.6,-56.1;Contagem,-19.93,-44.05;Aracaju,-10.92,-37.05;Joinville,-26.3,-48.85
ID;Jakarta,-6.18,106.83;Surabaya,-7.25,112.74;Bandung,-6.92,107.61;Bekasi,-6.23,107;Depok,-6.41,106.82;Tangerang,-6.17,106.64;Medan,3.59,98.67;Kota Semarang,-7.03,110.38;South Tangerang,-6.29,106.72;Semarang,-6.99,110.42;Palembang,-2.98,104.76;Makassar,-5.13,119.41;Batam,1.13,104.05;Malang,-7.97,112.63;Bandar Lampung,-5.43,105.26;Pekanbaru,0.53,101.45;Bogor,-6.6,106.8;Padang,-0.96,100.36;Kota Malang,-7.97,112.63;Samarinda,-0.5,117.15;Pontianak,-0.08,109.37;Tasikmalaya,-7.33,108.22;Denpasar,-8.67,115.23;Banjarmasin,-3.31,114.59;Serang,-6.12,106.15;Jambi,-1.63,103.61;Balikpapan,-1.24,116.86;Cimahi,-6.88,107.54;Surakarta,-7.57,110.82;Kupang,-10.16,123.58;Manado,1.49,124.84;Yogyakarta,-7.8,110.39;Jayapura,-2.54,140.7;Mataram,-8.58,116.12;Cilegon,-6.02,106.02;Palu,-0.89,119.87;Ambon,-3.7,128.18;Bengkulu,-3.8,102.26
PE;Lima,-12.06,-77.04;Arequipa,-16.4,-71.54;Trujillo,-8.11,-79.03;Vitarte,-12.02,-76.92;Callao,-12.05,-77.14;Chiclayo,-6.77,-79.84;Piura,-5.2,-80.63;Cusco,-13.52,-71.98;Chimbote,-9.07,-78.59;Huancayo,-12.07,-75.22;Iquitos,-3.73,-73.25
EG;Cairo,30.04,31.24;Alexandria,31.2,29.89;Giza,29.99,31.21;New Cairo,30.03,31.47;Shobra Elkhema,30.13,31.24;Port Said,31.26,32.31;Suez,29.97,32.53;Sinnuris,29.41,30.87;Dairut,27.57,30.82;Mansoura,31.05,31.38;Helwan,29.85,31.33;El Mahalla El Kubra,30.97,31.17;Manfalut,27.31,30.97;Shibin el-Qanater,30.31,31.32;Asyut,27.19,31.17;Faiyum,29.3,30.83;10th of Ramadan City,30.3,31.75;Esna,25.29,32.56;Tanta,30.78,31;Ismailia,30.58,32.27;Talkha,31.06,31.38;Samannud,30.96,31.24;Kom Ombo,24.47,32.95;Aswan,24.09,32.9;Zagazig,30.57,31.5;6th of October City,29.94,30.93;Damanhur,31.05,30.47;Damietta,31.42,31.82;Minya,28.08,30.75;Beni Suef,29.07,31.08;Luxor,25.7,32.64;Shibin El Kom,30.55,31;Sohag,26.56,31.69;Qena,26.17,32.72;Hurghada,27.26,33.81;Mallawi,27.73,30.84;Arish,31.13,33.8;Banha,30.46,31.18;Girga,26.34,31.89;Kafr El Sheikh,31.1,30.95;Sharm El Sheikh,27.85,34.3;Siwa Oasis,29.21,25.52;Dahab,28.49,34.5;Kharga Oasis,25.25,30.55
KR;Seoul,37.56,126.99;Busan,35.18,129.07;Incheon,37.46,126.65;Daegu,35.87,128.6;Gwangju,35.17,126.92;Daejeon,36.35,127.39;Suwon,37.29,127.01;Ulsan,35.55,129.32;Yongin,37.24,127.2;Goyang,37.66,126.83;Changwon,35.23,128.68;Hwaseong,37.2,126.77;Seongnam,37.44,127.14;Cheongju,36.64,127.49;Bucheon,37.5,126.78;Namyangju,37.64,127.21;Jeju,33.51,126.52;Cheonan,36.81,127.15;Jeonju,35.82,127.15;Ansan,37.32,126.82;Pyeongtaek,36.99,127.09;Gimhae,35.23,128.88;Paju,37.83,126.82;Pohang,36.03,129.37;Siheung,37.38,126.8;Uijeongbu,37.75,127.04;Masan,35.18,128.55;Gumi,36.21,128.35;Sejong,36.49,127.28;Gimpo,37.62,126.71
MY;Kuala Lumpur,3.15,101.7;Klang,3.03,101.45;Ipoh,4.6,101.07;Seberang Perai,5.41,100.37;Johor Bahru,1.46,103.76;George Town,5.41,100.33;Subang Jaya,3.06,101.59;Petaling Jaya,3.11,101.61;Kuantan,3.82,103.33;Shah Alam,3.08,101.53;Kota Bharu,6.13,102.25;Malacca City,2.19,102.25;Kota Kinabalu,5.97,116.07;Seremban,2.73,101.94;Sandakan,5.84,118.12;Muar,2.05,102.56
US;New York City,40.71,-74.01;Los Angeles,34.05,-118.24;Chicago,41.88,-87.63;Houston,29.76,-95.38;Phoenix,33.45,-112.07;Philadelphia,39.95,-75.16;San Antonio,29.43,-98.49;San Diego,32.72,-117.16;Dallas,32.78,-96.81;San Jose,37.3,-121.87;Charlotte,35.23,-80.84;Austin,30.3,-97.73;Jacksonville,30.32,-81.65;Fort Worth,32.76,-97.33;Columbus,39.96,-83;Indianapolis,39.77,-86.16;San Francisco,37.77,-122.42;St. Louis,38.63,-90.2;Seattle,47.6,-122.33;Denver,39.74,-104.98;Washington,38.9,-77.04;Nashville,36.16,-86.77;Oklahoma City,35.48,-97.54;El Paso,31.76,-106.49;Boston,42.36,-71.06;Portland,45.52,-122.68;Las Vegas,36.17,-115.15;Detroit,42.33,-83.05;Memphis,35.15,-90.05;Baltimore,39.29,-76.61;Milwaukee,43.05,-87.95;Albuquerque,35.08,-106.65;Tucson,32.22,-110.93;Fresno,36.78,-119.79;Sacramento,38.58,-121.49;Kansas City,39.05,-94.58;Raleigh,35.78,-78.64;Mesa,33.41,-111.83;Cincinnati,39.1,-84.51;Atlanta,33.75,-84.39;Omaha,41.26,-95.94;Colorado Springs,38.86,-104.79;Long Beach,33.77,-118.2;Miami,25.77,-80.19;Virginia Beach,36.85,-75.98;Buffalo,42.89,-78.88;Oakland,37.8,-122.25;Minneapolis,44.98,-93.27;Tulsa,36.13,-95.94;Bakersfield,35.37,-119.02;Wichita,37.69,-97.34;Arlington,32.71,-97.12;Aurora,39.71,-104.81;Tampa,27.95,-82.46;New Orleans,29.98,-90.08;Cleveland,41.5,-81.69;Honolulu,21.3,-157.86;Orlando,28.53,-81.39;Pittsburgh,40.44,-80;Anchorage,61.22,-149.89;Salt Lake City,40.75,-111.88
GB;London,51.51,-0.13;Birmingham,52.48,-1.9;Glasgow,55.86,-4.25;Manchester,53.48,-2.25;Leeds,53.8,-1.54;Sheffield,53.38,-1.47;Liverpool,53.41,-2.99;Edinburgh,55.95,-3.19;Bristol,51.45,-2.6;Cardiff,51.48,-3.18;Leicester,52.64,-1.13;Coventry,52.42,-1.52;Belfast,54.6,-5.93;Newcastle upon Tyne,54.98,-1.61;Nottingham,52.95,-1.15;Aberdeen,57.15,-2.1
IR;Tehran,35.69,51.39;Isfahan,32.65,51.67;Ahvaz,31.32,48.68;Kermanshah,34.32,47.07;Urmia,37.55,45.07;Rasht,37.28,49.59;Zahedan,29.49,60.85;Hamadan,34.8,48.52;Kerman,30.29,57.07;Yazd,31.9,54.37;Bandar Abbas,27.19,56.28;Arak,34.09,49.7;Eslamshahr,35.55,51.23;Zanjan,36.67,48.48;Sanandaj,35.31,47;Qazvin,36.29,50;Khorramabad,33.47,48.35;Gorgan,36.85,54.43
IQ;Baghdad,33.32,44.37;Mosul,36.34,43.13;Basra,30.52,47.81;Kirkuk,35.47,44.4;Sulaymaniyah,35.55,45.43;Ramadi,33.43,43.3;Erbil,36.19,44.01;Najaf,32.03,44.34;Karbala,32.62,44.03;Nasiriyah,31.04,46.26;Hillah,32.48,44.43;Amarah,31.83,47.15;Ctesiphon,33.09,44.58;Baqubah,33.74,44.64;Al Diwaniyah,31.99,44.92;Kut,32.51,45.82;Az Zubayr,30.39,47.71
CO;Bogotá,4.61,-74.08;Medellín,6.25,-75.57;Cali,3.44,-76.52;Barranquilla,10.98,-74.8;Cartagena,10.42,-75.53;Villavicencio,4.14,-73.63;Bucaramanga,7.12,-73.12;Pereira,4.81,-75.69;Ibagué,4.44,-75.2;Valledupar,10.46,-73.26;Santa Marta,11.24,-74.2;Manizales,5.07,-75.51;Pasto,1.21,-77.27;Montería,8.76,-75.89;Neiva,2.93,-75.29
SA;Riyadh,24.64,46.72;Jeddah,21.53,39.16;Mecca,21.42,39.83;Medina,24.47,39.61;Dammam,26.43,50.1;Tabuk,28.4,36.58;Hofuf,25.36,49.6;Ta'if,21.27,40.42;Burayda,26.33,43.97;Khamis Mushait,18.3,42.73;Hafar Al-Batin,28.43,45.96;Jubail,27,49.67;Abha,18.22,42.5;Yanbu,24.09,38.06;Najran,17.49,44.13;Khobar,26.3,50.22;Jizan,16.89,42.56
MM;Yangon,16.8,96.16;Mandalay,21.97,96.08;Naypyidaw,19.75,96.11;Hpa-An,16.89,97.63
CL;Santiago,-33.44,-70.65;Santo Domingo,-33.63,-71.65;Puente Alto,-33.62,-70.58
SG;Singapore,1.3,103.8
ET;Addis Ababa,9.04,38.75;Wolaita Sodo,6.86,37.76
TH;Bangkok,13.75,100.52;Chiang Mai,18.79,98.98;Phrae,18.14,100.14
CI;Abidjan,5.34,-4.03;Bouaké,7.68,-5.03;Korhogo,9.46,-5.63;San-Pédro,4.73,-6.63;Yamoussoukro,6.82,-5.27
KE;Nairobi,-1.29,36.82;Mombasa,-4.05,39.67;Kisumu,-0.1,34.75
AU;Sydney,-33.87,151.21;Melbourne,-37.81,144.96;Brisbane,-27.47,153.03;Perth,-31.96,115.86;Adelaide,-34.93,138.6;Gold Coast,-28.02,153.4;Canberra,-35.29,149.13;Hobart,-42.88,147.32;Cairns,-16.93,145.78;Darwin,-12.44,130.84
SD;Khartoum,15.6,32.53;Omdurman,15.68,32.46;Khartoum North,15.63,32.63;Port Sudan,19.62,37.22;El-Obeid,13.18,30.22;Kassala,15.45,36.4;Kosti,13.17,32.67;Nyala,12.05,24.88;Al Qadarif,14.03,35.38;Wad Madani,14.4,33.51
AF;Kabul,34.53,69.17;Kandahar,31.62,65.72;Herat,34.34,62.2;Mazar-i-Sharif,36.7,67.12;Kunduz,36.73,68.86
ZA;Johannesburg,-26.2,28.04;Cape Town,-33.93,18.42;City of Cape Town,-34,18.5;Soweto,-26.27,27.86;Pretoria,-25.75,28.19;Durban,-29.86,31.02;East London,-33.02,27.9;Bloemfontein,-29.1,26.22
TZ;Dar es Salaam,-6.82,39.28;Zanzibar City,-6.17,39.2;Mwanza,-2.52,32.9;Mbeya,-8.9,33.45;Morogoro,-6.82,37.66;Arusha,-3.37,36.68;Geita,-2.87,32.23;Dodoma,-6.18,35.75
ML;Bamako,12.65,-7.99
TW;New Taipei City,25.01,121.47;Taichung,24.14,120.68;Taipei,25.04,121.56;Taoyuan,24.99,121.31;Tainan,22.99,120.19;Hsinchu City,24.8,120.97;Keelung,25.13,121.74
JO;Amman,31.93,35.93;Irbid,32.56,35.85;Zarqa,32.08,36.1;Russeifa,32.02,36.05;Aqaba,29.53,35.01
AE;Dubai,25.27,55.31;Abu Dhabi,24.45,54.4;Sharjah,25.34,55.41;Al Ain,24.21,55.74;Ajman,25.4,55.48;Ras Al Khaimah,25.79,55.95
GH;Kumasi,6.7,-1.63;Accra,5.56,-0.2;Tamale,9.41,-0.85;Sekondi-Takoradi,4.92,-1.77
DE;Berlin,52.52,13.38;Hamburg,53.55,10;Munich,48.14,11.57;Cologne,50.94,6.96;Frankfurt,50.11,8.68;Bremen,53.13,8.73;Düsseldorf,51.23,6.78;Leipzig,51.34,12.37;Stuttgart,48.78,9.18;Dortmund,51.51,7.47;Essen,51.45,7.01;Dresden,51.05,13.74;Nuremberg,49.45,11.08;Hanover,52.37,9.74;Duisburg,51.43,6.76;Bochum,51.48,7.22;Wuppertal,51.27,7.18;Bonn,50.74,7.1;Mannheim,49.49,8.47;Freiburg im Breisgau,47.99,7.85
ES;Madrid,40.42,-3.7;Madrid city,40.41,-3.69;Barcelona,41.38,2.18;City of Valencia,39.46,-0.35;Seville city,37.39,-5.99;Zaragoza,41.66,-0.88;Málaga,36.72,-4.42;Málaga City,36.72,-4.42;Palma de Mallorca,39.57,2.65;Bilbao,43.26,-2.94;Las Palmas,28.13,-15.43;Alicante,38.35,-0.48;Granada,37.17,-3.6
MA;Casablanca,33.6,-7.62;Tangier,35.77,-5.8;Fez,34.04,-5;Marrakech,31.63,-7.98;Salé,34.05,-6.82;Meknes,33.88,-5.55;Agadir,30.42,-9.58;Rabat,34.02,-6.84;Kenitra,34.25,-6.58;Oujda,34.69,-1.91;Tétouan,35.57,-5.38;Beni Mellal,32.34,-6.36;Nador,35.17,-2.93;Essaouira,31.51,-9.77
BO;Santa Cruz de la Sierra,-17.79,-63.2;El Alto,-16.5,-68.16;La Paz,-16.5,-68.13;Cochabamba,-17.39,-66.16;Sucre,-19.05,-65.26
KW;Kuwait City,29.38,47.98;Al Ahmadi,29.09,48.07
YE;Sanaa,15.35,44.2;Aden,12.8,45.03;Al Hudaydah,14.8,42.95;Ta'izz,13.58,44.02;Ibb,13.97,44.17;Mukalla,14.53,49.13
UZ;Tashkent,41.31,69.28;Namangan,41,71.67;Andijan,40.78,72.35;Samarkand,39.65,66.98
UA;Kyiv,50.45,30.52;Kharkiv,49.99,36.23;Odesa,46.48,30.73;Dnipro,48.47,35.04;Donetsk,48.02,37.8;Lviv,49.84,24.03;Zaporizhzhia,47.85,35.12;Kryvyi Rih,47.91,33.39;Sevastopol,44.6,33.52;Mykolaiv,46.98,32;Luhansk,48.57,39.3;Vinnytsia,49.24,28.47
KP;Pyongyang,39.02,125.75;Hamhung,39.97,127.49;Chongjin,41.78,129.78;Sunchon,39.42,125.93;Nampo,38.73,125.4;Wonsan,39.17,127.43;Sinuiju,40.1,124.4
CA;Toronto,43.67,-79.39;Montreal,45.5,-73.59;Calgary,51.05,-114.06;Ottawa,45.42,-75.69;Edmonton,53.53,-113.5;Winnipeg,49.9,-97.14;Mississauga,43.6,-79.65;Vancouver,49.26,-123.11;Brampton,43.68,-79.77;Quebec City,46.82,-71.22;Hamilton,43.26,-79.87;Surrey,49.18,-122.85;Laval,45.58,-73.75;Halifax,44.65,-63.57;London,42.98,-81.25;Victoria,48.42,-123.37
CM;Douala,4.05,9.7;Yaoundé,3.86,11.52;Garoua,9.3,13.4;Bafoussam,5.47,10.42
IT;Rome,41.89,12.48;Milan,45.47,9.19;Naples,40.84,14.25;Turin,45.08,7.68;Palermo,38.12,13.36;Genoa,44.41,8.93;Bologna,44.49,11.34;Florence,43.77,11.25;Bari,41.13,16.87;Catania,37.5,15.09;Verona,45.44,10.99;Venice,45.44,12.33
SY;Damascus,33.51,36.29;Aleppo,36.2,37.16;Homs,34.73,36.72;Latakia,35.52,35.78;Hama,35.13,36.75;Douma,33.57,36.4;Deir ez-Zor,35.33,40.15
EC;Guayaquil,-2.19,-79.89;Quito,-0.22,-78.51;Cuenca,-2.9,-79
SO;North East State of Somalia,9.13,48.42;Mogadishu,2.04,45.34;Bosaso,11.28,49.18
CU;Havana,23.14,-82.36;Santiago de Cuba,20.02,-75.83;Holguin,20.89,-76.26
AO;Luanda,-8.81,13.23;Quilamba Quiaxi,-8.88,13.27;Lubango,-14.92,13.5;Viana,-8.91,13.37;Huambo,-12.77,15.74;Cazenga,-8.84,13.3;Cabinda,-5.57,12.2;Malanje,-9.54,16.34;Benguela,-12.55,13.42;Lobito,-12.35,13.55;Belas,-9.06,13.15;Luena,-11.78,19.91
ZM;Lusaka,-15.42,28.28;Kitwe,-12.82,28.21;Ndola,-12.97,28.63
BF;Ouagadougou,12.37,-1.53;Bobo-Dioulasso,11.18,-4.28
LB;Beirut,33.89,35.51;Tripoli,34.44,35.83;Sidon,33.56,35.38
DZ;Algiers,36.78,3.06;Oran,35.7,-0.63;Constantine,36.37,6.61;Annaba,36.9,7.77;Sétif,36.19,5.41;Blida,36.47,2.83;Béjaïa,36.75,5.06;Tlemcen,34.88,-1.32;Ouargla,31.95,5.32;Tamanrasset,22.79,5.52
AZ;Baku,40.37,49.84;Sumgait,40.6,49.67
VE;Caracas,10.51,-66.91;Maracaibo,10.63,-71.63;Valencia,10.17,-68;Maracay,10.25,-67.6;Barquisimeto,10.07,-69.35;Barinas,8.63,-70.22;Maturín,9.74,-63.19;Ciudad Guayana,8.32,-62.69;Catia La Mar,10.6,-67.03;Ciudad Bolívar,8.1,-63.55;Santa Teresa del Tuy,10.23,-66.65;Cumaná,10.45,-64.17;Cabimas,10.4,-71.43
KZ;Almaty,43.24,76.92;Shymkent,42.3,69.6;Astana,51.13,71.43;Karaganda,49.8,73.12;Taraz,42.88,71.37;Aktobe,50.28,57.23;Semey,50.41,80.23
DO;Santo Domingo,18.46,-69.94
TG;Lomé,6.13,1.22
ZW;Harare,-17.83,31.05;Masvingo,-20.07,30.83;Bulawayo,-20.17,28.57
CG;Brazzaville,-4.27,15.27;Pointe-Noire,-4.8,11.85
KH;Phnom Penh,11.57,104.92
FR;Paris,48.86,2.35;Marseille,43.3,5.38;Toulouse,43.6,1.44;Lyon,45.77,4.83;Nice,43.7,7.27;Nantes,47.22,-1.55;Montpellier,43.61,3.88;Strasbourg,48.57,7.75;Bordeaux,44.84,-0.58;Lille,50.63,3.06;Rennes,48.11,-1.68;Grenoble,45.19,5.73
AT;Vienna,48.21,16.37;Graz,47.07,15.44;Salzburg,47.8,13.04;Innsbruck,47.27,11.39
BY;Minsk,53.9,27.56;Gomel,52.44,30.98;Hrodna,53.67,23.82;Vitebsk,55.18,30.17;Mahilyow,53.91,30.34
PL;Katowice urban area,50.25,19;Warsaw,52.23,21.01;Kraków,50.06,19.94;Wrocław,51.11,17.03;Łódź,51.75,19.47;Poznań,52.41,16.93;Gdańsk,54.35,18.65;Szczecin,53.42,14.56
LR;Monrovia,6.31,-10.8
RW;Kigali,-1.95,30.11
RO;Bucharest,44.41,26.1
RS;City of Belgrade,44.82,20.47;Belgrade,44.82,20.46
UG;Kampala,0.31,32.58;Arua,3.03,30.91
HU;Budapest,47.5,19.04
GN;Conakry,9.51,-13.71;Siguiri,11.42,-9.16
PA;Panama City,8.97,-79.53
NE;Niamey,13.52,2.12
NZ;Auckland,-36.85,174.77;Christchurch,-43.53,172.64;Wellington,-41.29,174.78;Dunedin,-45.87,170.5
MR;Nouakchott,18.09,-15.98
SN;Dakar,14.67,-17.43;Pikine,14.74,-17.4;Touba,14.87,-15.9;Thiès,14.79,-16.92
OM;Muscat,23.61,58.59;Seeb,23.67,58.16;Salalah,17.02,54.09;Sohar,24.34,56.73;Nizwa,22.93,57.53
CZ;Prague,50.09,14.42;Brno,49.2,16.61
MN;Ulaanbaatar,47.92,106.91
GE;Tbilisi,41.72,44.79
UY;Montevideo,-34.91,-56.19
LY;Tripoli,32.89,13.19;Benghazi,32.12,20.07;Misrata,32.38,15.09;Sabha,27.03,14.43
MG;Antananarivo,-18.91,47.52
BG;Sofia,42.7,23.32
KG;Bishkek,42.87,74.57;Osh,40.53,72.78
QA;Doha,25.29,51.53;Al Rayyan,25.31,51.37
MZ;Maputo,-25.97,32.57;Matola,-25.97,32.47;Nampula,-15.12,39.27;Beira,-19.83,34.85
AM;Yerevan,40.18,44.51
TD;N'Djamena,12.11,15.05
HN;Tegucigalpa,14.11,-87.2;San Pedro Sula,15.51,-88.03
IL;Jerusalem,31.78,35.23;Tel Aviv,32.08,34.78;Haifa,32.82,35
PS;Jerusalem,31.78,35.23;Gaza City,31.51,34.46;East Jerusalem,31.78,35.23;Hebron,31.54,35.1;Khan Yunis,31.34,34.3;Nablus,32.22,35.26;Ramallah,31.9,35.2;Bethlehem,31.7,35.21
TM;Ashgabat,37.95,58.38
GT;Guatemala City,14.64,-90.51;Mixco,14.63,-90.61;Villa Nueva,14.53,-90.6
MW;Lilongwe,-13.99,33.77;Blantyre,-15.79,35.01
HT;Port-au-Prince,18.55,-72.34;Carrefour,18.53,-72.4;Pétion-Ville,18.51,-72.29;Gonaïves,19.45,-72.69
SE;Stockholm,59.33,18.07;Gothenburg,57.71,11.97;Malmö,55.58,13;Uppsala,59.85,17.64
ER;Asmara,15.33,38.92
SL;Freetown,8.49,-13.24
LA;Vientiane,17.98,102.63
TJ;Dushanbe,38.57,68.79
JM;Kingston,17.97,-76.79
NL;Amsterdam,52.37,4.88;Utrecht,52.09,5.12;Eindhoven,51.43,5.48;Groningen,53.22,6.57
GA;Libreville,0.41,9.44
CF;Bangui,4.37,18.56
NP;Kathmandu,27.71,85.32;Lalitpur,27.68,85.33;Bharatpur,27.68,84.43;Pokhara,28.21,83.99
BJ;Cotonou,6.37,2.42;Porto-Novo,6.48,2.62
HR;Zagreb,45.81,15.98
NO;Oslo,59.91,10.74;Bergen,60.39,5.32;Trondheim,63.44,10.4;Stavanger,58.97,5.73;Tromsø,69.65,18.96
FI;Helsinki,60.17,24.94;Tampere,61.5,23.76;Turku,60.45,22.27
DK;Copenhagen,55.68,12.57;Aarhus,56.16,10.21;Odense,55.4,10.38
BI;Bujumbura,-3.38,29.36;Gitega,-3.43,29.93
LK;Colombo,6.93,79.86;Sri Jayawardenepura Kotte,6.9,79.92
GR;Athens,37.98,23.73;Thessaloniki,40.64,22.94;Heraklion,35.34,25.13
LT;Vilnius,54.69,25.28
DJ;Djibouti,11.6,43.15
TN;Tunis,36.8,10.18;Sfax,34.74,10.76;Sousse,35.83,10.63;Kairouan,35.68,10.1;Bizerte,37.27,9.87;Gabès,33.88,10.1
IE;Dublin,53.35,-6.26;Dublin City,53.36,-6.25;Cork,51.9,-8.47;Galway,53.27,-9.05;Limerick,52.67,-8.62
LV;Riga,56.95,24.11
MD;Chișinău,47.02,28.84
PT;Lisbon,38.71,-9.14;Porto,41.15,-8.61;Faro,37.02,-7.94
BE;Antwerp,51.22,4.4;Ghent,51.05,3.73;Brussels,50.85,4.35;Bruges,51.21,3.22
SS;Juba,4.85,31.58
GW;Bissau,11.86,-15.58
NA;Windhoek,-22.57,17.08
SK;Bratislava,48.15,17.11
PY;Asunción,-25.28,-57.63
EE;Tallinn,59.44,24.75
CH;Zurich,47.37,8.54;Geneva,46.2,6.15;Basel,47.56,7.59;Lausanne,46.53,6.63;Bern,46.95,7.45
MK;Skopje,42,21.43
AL;Tirana,41.33,19.82
LS;Maseru,-29.31,27.48
PR;San Juan,18.47,-66.12
CR;San José,9.93,-84.08
SV;San Salvador,13.7,-89.19
PG;Port Moresby,-9.48,147.15
BH;Manama,26.22,50.58
SI;Ljubljana,46.05,14.51
BA;Sarajevo,43.86,18.41
BW;Gaborone,-24.66,25.91
GY;Georgetown,6.81,-58.15
BS;Nassau,25.08,-77.34
XK;Pristina,42.67,21.17
SR;Paramaribo,5.87,-55.17
TL;Dili,-8.55,125.58
CV;Praia,14.92,-23.51
RE;Saint-Denis,-20.88,55.45
ME;Podgorica,42.44,19.26
MU;Port Louis,-20.16,57.5
IS;Reykjavík,64.15,-21.93;Akureyri,65.68,-18.09
LU;Luxembourg,49.61,6.13
CW;Willemstad,12.11,-68.94
MV;Malé,4.17,73.51
SZ;Lobamba,-26.45,31.21;Mbabane,-26.32,31.13
BT;Thimphu,27.47,89.63
BB;Bridgetown,13.1,-59.62
NC;Nouméa,-22.27,166.45
FJ;Suva,-18.13,178.44
KM;Moroni,-11.7,43.25
SB;Honiara,-9.43,159.95
MQ;Fort-de-France,14.6,-61.07
YT;Mamoudzou,-12.78,45.23;Dzaoudzi,-12.79,45.27
ST;São Tomé,0.34,6.73
KI;South Tarawa,1.33,172.97
GF;Cayenne,4.94,-52.34
CY;Nicosia,35.17,33.37
BN;Bandar Seri Begawan,4.92,114.92
VU;Port Vila,-17.73,168.32
TT;Port of Spain,10.67,-61.52
MP;Saipan,15.21,145.75
MC;Monaco,43.73,7.42
WS;Apia,-13.83,-171.83
JE;Saint Helier,49.19,-2.11
GI;Gibraltar,36.14,-5.35
GD;St. George's,12.05,-61.75
GM;Banjul,13.45,-16.58
MH;Majuro,7.09,171.38
AW;Oranjestad,12.52,-70.04
KY;George Town,19.3,-81.38
IM;Douglas,54.15,-4.48
PF;Papeete,-17.54,-149.57
SC;Victoria,-4.62,55.45
VC;Kingstown,13.16,-61.23
AD;Andorra la Vella,42.51,1.52
TO;Nukuʻalofa,-21.13,-175.2
AG;St. John's,17.12,-61.84
BZ;Belmopan,17.25,-88.77
LC;Castries,14.01,-60.99
GL;Nuuk,64.17,-51.73
DM;Roseau,15.3,-61.38
VI;Charlotte Amalie,18.35,-64.95
FO;Tórshavn,62.01,-6.77
KN;Basseterre,17.3,-62.73
VG;Road Town,18.43,-64.62
AX;Mariehamn,60.1,19.94
GP;Basse-Terre,16,-61.73
BL;Gustavia,17.9,-62.85
FM;Palikir,6.92,158.19
TV;Funafuti,-8.5,179.12
MF;Marigot,18.07,-63.08
LI;Vaduz,47.14,9.52
PM;Saint-Pierre,46.78,-56.18
MT;Valletta,35.9,14.51
CK;Avarua,-21.21,-159.77
TC;Cockburn Town,21.46,-71.14
SM;San Marino,43.93,12.45
BM;Hamilton,32.3,-64.78
AS;Pago Pago,-14.28,-170.7
FK;Stanley,-51.69,-57.85
GQ;Ciudad de la Paz,1.59,10.82
CX;Flying Fish Cove,-10.42,105.68
SX;Philipsburg,18.02,-63.04
WF;Mata-Utu,-13.28,-176.17
AI;The Valley,18.22,-63.05
VA;Vatican City,41.9,12.45
GU;Hagåtña,13.48,144.75
SH;Jamestown,-15.93,-5.72
NU;Alofi,-19.06,-169.92
AC;Georgetown,-7.93,-14.41
MS;Brades,16.79,-62.21;Plymouth,16.71,-62.22
CC;West Island,-12.19,96.83
PN;Adamstown,-25.07,-130.1
GS;King Edward Point,-54.28,-36.49
TF;Port-aux-Français,-49.35,70.22
NF;Kingston,-29.05,167.97
TA;Edinburgh of the Seven Seas,-37.07,-12.31
NI;Managua,12.15,-86.27
PW;Ngerulmud,7.5,134.62
GG;Saint Peter Port,49.46,-2.55`;

const countries = new Intl.DisplayNames(['en'], { type: 'region' });
/** "Malmö" is also found as "malmo". */
const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

let all = null;
const cities = () =>
  (all ??= lines.split('\n').flatMap((line) => {
    const [country, ...places] = line.split(';');
    return places.map((place) => {
      const [name, lat, lon] = place.split(',');
      const area = countries.of(country);
      return { name, country: area, lat: Number(lat), lon: Number(lon), text: plain(name) };
    });
  }));

/** Cities with this name, those that start with it first. A country finds its cities too. */
export function findCities(words, most = 8) {
  const query = plain(words.trim());
  if (query.length < 2) return [];
  const rank = (city) =>
    city.text.startsWith(query)
      ? 0
      : city.text.includes(query)
        ? 1
        : plain(city.country).startsWith(query)
          ? 2
          : 3;
  return [0, 1, 2]
    .flatMap((step) => cities().filter((city) => rank(city) === step))
    .slice(0, most)
    .map(({ name, country, lat, lon }) => ({ name, country, lat, lon }));
}
